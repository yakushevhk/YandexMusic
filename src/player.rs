//! Фоновый аудиоплеер на базе `rodio` с ленивой инициализацией аудиоустройства.
//!
//! Потоки хранятся только в оперативной памяти во время прослушивания. Это осознанное
//! ограничение неофициального open-source клиента, а не offline-download функция.

use rodio::{
    cpal::traits::{DeviceTrait, HostTrait},
    source::SeekError,
    ChannelCount, Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, SampleRate,
};
use std::collections::VecDeque;
use std::io::{self, Cursor, Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

// ProgressiveAudio — это не offline-cache: сетевой поток складывается только в память
// процесса и никогда не пишется на диск. Плеер начинает декодирование после первых
// аудиобайт, а seek назад возможен сразу, потому что уже скачанный префикс остаётся в RAM.
// Если decoder просит далёкий seek вперёд или назад, основной reader перезапускает поток
// HTTP Range-запросом от нужного байта. Для длинных глав и подкастов это принципиально:
// иначе перемотка на середину часового выпуска потребовала бы скачать весь префикс.
pub type RestartFactory = dyn Fn(u64) -> io::Result<Box<dyn Read + Send>> + Send + Sync;

// Progressive streams are memory-only by design, but memory-only must not mean
// unbounded. 256 MiB covers normal tracks and long compressed talk formats while
// turning pathological/lossless endless streams into an explicit terminal error.
const MAX_PROGRESSIVE_BUFFER_BYTES: usize = 256 * 1024 * 1024;

struct ProgressiveState {
    inner: Mutex<ProgressiveInner>,
    memory_limit: usize,
    available: Condvar,
    cancel: AtomicBool,
    restart_at: std::sync::atomic::AtomicU64,
    restart_generation: std::sync::atomic::AtomicU64,
}

struct ProgressiveInner {
    base: u64,
    bytes: Vec<u8>,
    done: bool,
    error: Option<String>,
    error_restartable: bool,
    generation: u64,
    max_downloaded_end: u64,
}

fn wait_for_restart_or_cancel(state: &ProgressiveState, generation: u64) -> bool {
    loop {
        if state.cancel.load(Ordering::Relaxed) {
            return false;
        }
        if state.restart_generation.load(Ordering::Relaxed) != generation {
            return true;
        }
        thread::sleep(Duration::from_millis(20));
    }
}

pub struct ProgressiveReader {
    state: Arc<ProgressiveState>,
    position: u64,
    byte_len: Option<u64>,
    primary: bool,
    can_restart: bool,
    worker: Option<JoinHandle<()>>,
}

impl ProgressiveReader {
    #[cfg(test)]
    pub fn new<R>(source: R, byte_len: Option<u64>) -> Self
    where
        R: Read + Send + 'static,
    {
        Self::with_restart(source, byte_len, None)
    }

    pub fn with_restart<R>(
        source: R,
        byte_len: Option<u64>,
        restart: Option<Arc<RestartFactory>>,
    ) -> Self
    where
        R: Read + Send + 'static,
    {
        Self::with_restart_memory_limit(source, byte_len, restart, MAX_PROGRESSIVE_BUFFER_BYTES)
    }

    fn with_restart_memory_limit<R>(
        source: R,
        byte_len: Option<u64>,
        restart: Option<Arc<RestartFactory>>,
        memory_limit: usize,
    ) -> Self
    where
        R: Read + Send + 'static,
    {
        let state = Arc::new(ProgressiveState {
            memory_limit,
            inner: Mutex::new(ProgressiveInner {
                base: 0,
                bytes: Vec::with_capacity(byte_len.unwrap_or(0).min(1024 * 1024) as usize),
                done: false,
                error: None,
                error_restartable: false,
                generation: 0,
                max_downloaded_end: 0,
            }),
            available: Condvar::new(),
            cancel: AtomicBool::new(false),
            restart_at: std::sync::atomic::AtomicU64::new(0),
            restart_generation: std::sync::atomic::AtomicU64::new(0),
        });
        let worker_state = Arc::clone(&state);
        let can_restart = restart.is_some();
        let mut source: Box<dyn Read + Send> = Box::new(source);
        let worker = thread::Builder::new()
            .name("yf-progressive".into())
            .spawn(move || {
                let mut chunk = [0_u8; 32 * 1024];
                let mut generation = 0_u64;
                'worker: loop {
                    if worker_state.cancel.load(Ordering::Relaxed) {
                        let mut inner =
                            worker_state.inner.lock().unwrap_or_else(|e| e.into_inner());
                        inner.done = true;
                        inner.bytes.clear();
                        worker_state.available.notify_all();
                        break;
                    }

                    let requested_generation =
                        worker_state.restart_generation.load(Ordering::Relaxed);
                    if requested_generation != generation {
                        if let Some(factory) = restart.as_ref() {
                            let start = worker_state.restart_at.load(Ordering::Relaxed);
                            match factory(start) {
                                Ok(next_source) => {
                                    source = next_source;
                                    generation = requested_generation;
                                    let mut inner = worker_state
                                        .inner
                                        .lock()
                                        .unwrap_or_else(|e| e.into_inner());
                                    if inner.generation <= generation {
                                        inner.base = start;
                                        inner.bytes = Vec::new();
                                        inner.done = false;
                                        inner.error = None;
                                        inner.error_restartable = false;
                                        inner.generation = generation;
                                    }
                                    worker_state.available.notify_all();
                                    continue;
                                }
                                Err(err) => {
                                    let mut inner = worker_state
                                        .inner
                                        .lock()
                                        .unwrap_or_else(|e| e.into_inner());
                                    if inner.generation <= requested_generation {
                                        inner.base = start;
                                        inner.bytes.clear();
                                        inner.done = true;
                                        inner.error = Some(format!("Range seek failed: {err}"));
                                        inner.error_restartable = true;
                                        inner.generation = requested_generation;
                                    }
                                    worker_state.available.notify_all();
                                    generation = requested_generation;
                                    drop(inner);
                                    if !wait_for_restart_or_cancel(&worker_state, generation) {
                                        break 'worker;
                                    }
                                    continue 'worker;
                                }
                            }
                        } else {
                            generation = requested_generation;
                        }
                    }

                    match source.read(&mut chunk) {
                        Ok(0) => {
                            if worker_state.restart_generation.load(Ordering::Relaxed) == generation
                            {
                                let mut inner =
                                    worker_state.inner.lock().unwrap_or_else(|e| e.into_inner());
                                if inner.generation == generation {
                                    inner.done = true;
                                    let buffered_end =
                                        inner.base.saturating_add(inner.bytes.len() as u64);
                                    if let Some(len) = byte_len {
                                        if buffered_end < len && inner.error.is_none() {
                                            inner.error = Some(format!(
                                                "progressive stream truncated at {buffered_end} of {len} bytes"
                                            ));
                                        }
                                    }
                                }
                                drop(inner);
                                worker_state.available.notify_all();
                                if restart.is_none() {
                                    break;
                                }
                                loop {
                                    if worker_state.cancel.load(Ordering::Relaxed) {
                                        break 'worker;
                                    }
                                    if worker_state.restart_generation.load(Ordering::Relaxed)
                                        != generation
                                    {
                                        break;
                                    }
                                    thread::sleep(Duration::from_millis(20));
                                }
                            }
                        }
                        Ok(read) => {
                            if worker_state.cancel.load(Ordering::Relaxed) {
                                let mut inner = worker_state
                                    .inner
                                    .lock()
                                    .unwrap_or_else(|e| e.into_inner());
                                inner.done = true;
                                inner.bytes.clear();
                                worker_state.available.notify_all();
                                break 'worker;
                            }
                            if worker_state.restart_generation.load(Ordering::Relaxed) == generation
                            {
                                let mut limit_exceeded = false;
                                {
                                    let mut inner = worker_state
                                        .inner
                                        .lock()
                                        .unwrap_or_else(|e| e.into_inner());
                                    if inner.generation == generation {
                                        let len = inner.bytes.len();
                                        let allowed = read.min(
                                            worker_state.memory_limit.saturating_sub(len),
                                        );
                                        inner.bytes.extend_from_slice(&chunk[..allowed]);
                                        inner.max_downloaded_end = inner.max_downloaded_end.max(
                                            inner.base.saturating_add(inner.bytes.len() as u64),
                                        );
                                        if allowed < read {
                                            inner.done = true;
                                            inner.error = Some(format!(
                                                "progressive memory limit {} bytes exceeded",
                                                worker_state.memory_limit
                                            ));
                                            inner.error_restartable = false;
                                            limit_exceeded = true;
                                        }
                                    }
                                }
                                worker_state.available.notify_all();
                                if limit_exceeded {
                                    break 'worker;
                                }
                            }
                        }
                        Err(err) => {
                            if worker_state.restart_generation.load(Ordering::Relaxed) == generation
                            {
                                let mut inner =
                                    worker_state.inner.lock().unwrap_or_else(|e| e.into_inner());
                                if inner.generation == generation {
                                    inner.done = true;
                                    inner.error = Some(err.to_string());
                                    inner.error_restartable = true;
                                }
                                worker_state.available.notify_all();
                                drop(inner);
                                if restart.is_some() {
                                    if !wait_for_restart_or_cancel(&worker_state, generation) {
                                        break 'worker;
                                    }
                                    continue 'worker;
                                }
                                break;
                            }
                        }
                    }
                }
            })
            .expect("spawn progressive stream worker");
        Self {
            state,
            position: 0,
            byte_len,
            primary: true,
            can_restart,
            worker: Some(worker),
        }
    }

    fn secondary(&self) -> Self {
        Self {
            state: Arc::clone(&self.state),
            position: 0,
            byte_len: self.byte_len,
            primary: false,
            can_restart: false,
            worker: None,
        }
    }

    fn secondary_with_restart(&self) -> Self {
        Self {
            state: Arc::clone(&self.state),
            position: 0,
            byte_len: self.byte_len,
            primary: false,
            can_restart: true,
            worker: None,
        }
    }

    pub fn buffered_fraction(&self) -> Option<f32> {
        let inner = self.state.inner.lock().unwrap_or_else(|e| e.into_inner());
        if inner.done && inner.error.is_none() {
            return Some(1.0);
        }
        self.byte_len.map(|len| {
            if len == 0 {
                1.0
            } else {
                (inner.max_downloaded_end as f32 / len as f32).clamp(0.0, 1.0)
            }
        })
    }

    fn request_restart(&self, position: u64) {
        if self.state.restart_at.load(Ordering::Relaxed) != position {
            self.state.restart_at.store(position, Ordering::Relaxed);
            self.state
                .restart_generation
                .fetch_add(1, Ordering::Relaxed);
        }
        self.state.available.notify_all();
    }
}

impl Drop for ProgressiveReader {
    fn drop(&mut self) {
        if self.primary {
            self.state.cancel.store(true, Ordering::Relaxed);
            self.state.available.notify_all();
            if let Some(worker) = self.worker.take() {
                // Never block the UI/player thread on a stalled network read.
                let _ = thread::Builder::new()
                    .name("yf-progressive-reap".into())
                    .spawn(move || {
                        let _ = worker.join();
                    });
            }
        }
    }
}

impl Read for ProgressiveReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        loop {
            let mut inner = self.state.inner.lock().unwrap_or_else(|e| e.into_inner());
            let end = inner.base.saturating_add(inner.bytes.len() as u64);
            if self.position >= inner.base && self.position < end {
                let offset = (self.position - inner.base) as usize;
                let available = inner.bytes.len() - offset;
                let count = available.min(buf.len());
                buf[..count].copy_from_slice(&inner.bytes[offset..offset + count]);
                self.position += count as u64;
                return Ok(count);
            }
            if self.byte_len.is_some_and(|len| self.position >= len) {
                return Ok(0);
            }

            let before_buffer = self.position < inner.base;
            let far_after_buffer = self.position > end.saturating_add(256 * 1024);
            let restart_requested = before_buffer || far_after_buffer;
            if restart_requested {
                if !self.can_restart {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "progressive reader position was evicted by a range restart",
                    ));
                }
                self.request_restart(self.position);
            }
            let mut current_restart_generation =
                self.state.restart_generation.load(Ordering::Relaxed);
            if inner.error.is_some()
                && inner.error_restartable
                && inner.generation == current_restart_generation
                && self.can_restart
                && self.position != self.state.restart_at.load(Ordering::Relaxed)
            {
                self.request_restart(self.position);
                current_restart_generation = self.state.restart_generation.load(Ordering::Relaxed);
            }
            if let Some(error) = inner.error.clone() {
                if inner.generation == current_restart_generation {
                    return Err(io::Error::other(error));
                }
            }
            if inner.done && self.position >= end && inner.generation == current_restart_generation
            {
                return Ok(0);
            }
            if self.state.cancel.load(Ordering::Relaxed) {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "progressive stream cancelled",
                ));
            }

            let (guard, _) = self
                .state
                .available
                .wait_timeout(inner, Duration::from_millis(100))
                .unwrap_or_else(|e| e.into_inner());
            inner = guard;
            drop(inner);
        }
    }
}

impl Seek for ProgressiveReader {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let next = match pos {
            SeekFrom::Start(value) => value as i128,
            SeekFrom::End(offset) => {
                let Some(len) = self.byte_len else {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "progressive stream total length is unknown",
                    ));
                };
                len as i128 + offset as i128
            }
            SeekFrom::Current(offset) => self.position as i128 + offset as i128,
        };
        if next < 0 || next > u64::MAX as i128 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid progressive stream seek",
            ));
        }
        self.position = next as u64;
        Ok(self.position)
    }
}

pub enum AudioData {
    Memory(Cursor<Arc<[u8]>>),
    Progressive(ProgressiveReader),
}

impl AudioData {
    pub fn memory(bytes: Arc<[u8]>) -> Self {
        Self::Memory(Cursor::new(bytes))
    }

    pub fn progressive_with_restart<R>(
        source: R,
        byte_len: Option<u64>,
        restart: Arc<RestartFactory>,
    ) -> Self
    where
        R: Read + Send + 'static,
    {
        Self::Progressive(ProgressiveReader::with_restart(
            source,
            byte_len,
            Some(restart),
        ))
    }

    pub fn byte_len(&self) -> Option<u64> {
        match self {
            Self::Memory(cursor) => Some(cursor.get_ref().len() as u64),
            Self::Progressive(reader) => reader.byte_len,
        }
    }

    pub fn try_clone(&self) -> Option<Self> {
        match self {
            Self::Memory(cursor) => Some(Self::Memory(cursor.clone())),
            Self::Progressive(reader) => Some(Self::Progressive(reader.secondary())),
        }
    }

    pub fn try_clone_with_restart(&self) -> Option<Self> {
        match self {
            Self::Memory(cursor) => Some(Self::Memory(cursor.clone())),
            Self::Progressive(reader) => Some(Self::Progressive(reader.secondary_with_restart())),
        }
    }

    pub fn buffered_fraction(&self) -> Option<f32> {
        match self {
            Self::Memory(_) => Some(1.0),
            Self::Progressive(reader) => reader.buffered_fraction(),
        }
    }

    fn progressive_state(&self) -> Option<Arc<ProgressiveState>> {
        match self {
            Self::Memory(_) => None,
            Self::Progressive(reader) => Some(Arc::clone(&reader.state)),
        }
    }
}

impl Read for AudioData {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Memory(cursor) => cursor.read(buf),
            Self::Progressive(reader) => reader.read(buf),
        }
    }
}

impl Seek for AudioData {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        match self {
            Self::Memory(cursor) => cursor.seek(pos),
            Self::Progressive(reader) => reader.seek(pos),
        }
    }
}

impl std::fmt::Debug for AudioData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Memory(cursor) => f
                .debug_tuple("Memory")
                .field(&cursor.get_ref().len())
                .finish(),
            Self::Progressive(reader) => f
                .debug_struct("Progressive")
                .field("byte_len", &reader.byte_len)
                .finish(),
        }
    }
}

// Canonical ten-band EQ реализован как in-memory DSP перед отправкой в output mixer.
// Никакие обработанные аудиоданные не сохраняются: фильтрация живёт только в потоке.
const EQ_FREQUENCIES: [f32; 10] = [
    60.0, 170.0, 310.0, 600.0, 1_000.0, 3_000.0, 6_000.0, 12_000.0, 14_000.0, 16_000.0,
];

struct EqShared {
    bands: [AtomicU32; 10],
    preamp: AtomicU32,
}

impl EqShared {
    fn new() -> Self {
        Self {
            bands: std::array::from_fn(|_| AtomicU32::new(1.0_f32.to_bits())),
            preamp: AtomicU32::new(1.0_f32.to_bits()),
        }
    }

    fn set_preamp(&self, gain: f32) {
        self.preamp
            .store(gain.clamp(0.5, 1.5).to_bits(), Ordering::Relaxed);
    }

    fn set_bands_db(&self, bands_db: &[f32; 10]) {
        for (slot, db) in self.bands.iter().zip(bands_db) {
            let linear = 10.0_f32.powf(db.clamp(-12.0, 12.0) / 20.0);
            slot.store(linear.to_bits(), Ordering::Relaxed);
        }
    }

    fn gains(&self) -> [f32; 10] {
        std::array::from_fn(|index| f32::from_bits(self.bands[index].load(Ordering::Relaxed)))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BiquadKind {
    LowShelf,
    Peaking,
    HighShelf,
}

#[derive(Clone)]
struct BiquadState {
    kind: BiquadKind,
    frequency: f32,
    sample_rate: f32,
    gain: f32,
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl BiquadState {
    fn new(kind: BiquadKind, frequency: f32, sample_rate: f32) -> Self {
        Self {
            kind,
            frequency: frequency.min(sample_rate * 0.49).max(1.0),
            sample_rate,
            gain: f32::NAN,
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    // RBJ Audio EQ Cookbook coefficients; официальный клиент использует Q=1,
    // lowshelf на первой полосе, highshelf на последней и peaking между ними.
    fn configure(&mut self, gain: f32) {
        // `gain` is already linear (10^(dB/20)); RBJ expects A = 10^(dB/40).
        let amplitude = gain.max(0.0001).sqrt();
        let omega = std::f32::consts::TAU * self.frequency / self.sample_rate.max(1.0);
        let sin = omega.sin();
        let cos = omega.cos();
        let alpha = sin / 2.0;
        let sqrt_amplitude = amplitude.sqrt();
        let (b0, b1, b2, a0, a1, a2) = match self.kind {
            BiquadKind::Peaking => (
                1.0 + alpha * amplitude,
                -2.0 * cos,
                1.0 - alpha * amplitude,
                1.0 + alpha / amplitude,
                -2.0 * cos,
                1.0 - alpha / amplitude,
            ),
            BiquadKind::LowShelf => (
                amplitude
                    * ((amplitude + 1.0) - (amplitude - 1.0) * cos + 2.0 * sqrt_amplitude * alpha),
                2.0 * amplitude * ((amplitude - 1.0) - (amplitude + 1.0) * cos),
                amplitude
                    * ((amplitude + 1.0) - (amplitude - 1.0) * cos - 2.0 * sqrt_amplitude * alpha),
                (amplitude + 1.0) + (amplitude - 1.0) * cos + 2.0 * sqrt_amplitude * alpha,
                -2.0 * ((amplitude - 1.0) + (amplitude + 1.0) * cos),
                (amplitude + 1.0) + (amplitude - 1.0) * cos - 2.0 * sqrt_amplitude * alpha,
            ),
            BiquadKind::HighShelf => (
                amplitude
                    * ((amplitude + 1.0) + (amplitude - 1.0) * cos + 2.0 * sqrt_amplitude * alpha),
                -2.0 * amplitude * ((amplitude - 1.0) + (amplitude + 1.0) * cos),
                amplitude
                    * ((amplitude + 1.0) + (amplitude - 1.0) * cos - 2.0 * sqrt_amplitude * alpha),
                (amplitude + 1.0) - (amplitude - 1.0) * cos + 2.0 * sqrt_amplitude * alpha,
                2.0 * ((amplitude - 1.0) - (amplitude + 1.0) * cos),
                (amplitude + 1.0) - (amplitude - 1.0) * cos - 2.0 * sqrt_amplitude * alpha,
            ),
        };
        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
        self.gain = gain;
    }

    fn process(&mut self, input: f32, gain: f32) -> f32 {
        if self.gain != gain {
            self.configure(gain);
        }
        let output = self.b0 * input + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = input;
        self.y2 = self.y1;
        self.y1 = output;
        output
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.x2 = 0.0;
        self.y1 = 0.0;
        self.y2 = 0.0;
    }
}

#[derive(Clone)]
struct EqChannelState {
    low: f32,
    high_out: f32,
    previous_input: f32,
    bands: Vec<BiquadState>,
}

impl EqChannelState {
    fn new(sample_rate: f32) -> Self {
        Self {
            low: 0.0,
            high_out: 0.0,
            previous_input: 0.0,
            bands: EQ_FREQUENCIES
                .iter()
                .enumerate()
                .map(|(index, frequency)| {
                    let kind = if index == 0 {
                        BiquadKind::LowShelf
                    } else if index == EQ_FREQUENCIES.len() - 1 {
                        BiquadKind::HighShelf
                    } else {
                        BiquadKind::Peaking
                    };
                    BiquadState::new(kind, *frequency, sample_rate)
                })
                .collect(),
        }
    }

    fn reset(&mut self) {
        self.low = 0.0;
        self.high_out = 0.0;
        self.previous_input = 0.0;
        for band in &mut self.bands {
            band.reset();
        }
    }
}

/// Живой анализ PCM перед output mixer. Данные используются только для визуализации
/// и никуда не сохраняются: накапливаются RMS-суммы текущего 100ms окна.
pub struct LiveAudioAnalysis {
    low: AtomicU32,
    mid: AtomicU32,
    high: AtomicU32,
    pulse: AtomicU32,
}

impl LiveAudioAnalysis {
    pub fn new() -> Self {
        Self {
            low: AtomicU32::new(0.0_f32.to_bits()),
            mid: AtomicU32::new(0.0_f32.to_bits()),
            high: AtomicU32::new(0.0_f32.to_bits()),
            pulse: AtomicU32::new(0.0_f32.to_bits()),
        }
    }

    pub fn bands(&self) -> (f32, f32, f32) {
        (
            f32::from_bits(self.low.load(Ordering::Relaxed)),
            f32::from_bits(self.mid.load(Ordering::Relaxed)),
            f32::from_bits(self.high.load(Ordering::Relaxed)),
        )
    }

    pub fn pulse(&self) -> f32 {
        f32::from_bits(self.pulse.load(Ordering::Relaxed))
    }

    fn publish(&self, low: f32, mid: f32, high: f32) {
        let current_low = f32::from_bits(self.low.load(Ordering::Relaxed));
        let current_mid = f32::from_bits(self.mid.load(Ordering::Relaxed));
        let current_high = f32::from_bits(self.high.load(Ordering::Relaxed));
        let onset = (low - current_low).max(0.0) * 0.62
            + (mid - current_mid).max(0.0) * 0.26
            + (high - current_high).max(0.0) * 0.12;
        let pulse_target = (onset * 6.0).clamp(0.0, 1.0);
        let current_pulse = f32::from_bits(self.pulse.load(Ordering::Relaxed));
        let pulse_alpha = if pulse_target > current_pulse {
            0.76
        } else {
            0.18
        };
        let pulse = (current_pulse + (pulse_target - current_pulse) * pulse_alpha).clamp(0.0, 1.0);
        self.pulse.store(pulse.to_bits(), Ordering::Relaxed);

        let write = |slot: &AtomicU32, target: f32| {
            let current = f32::from_bits(slot.load(Ordering::Relaxed));
            let alpha = if target > current { 0.58 } else { 0.28 };
            let value = (current + (target - current) * alpha).clamp(0.0, 1.0);
            slot.store(value.to_bits(), Ordering::Relaxed);
        };
        write(&self.low, low);
        write(&self.mid, mid);
        write(&self.high, high);
    }

    fn decay(&self, factor: f32) {
        for slot in [&self.low, &self.mid, &self.high, &self.pulse] {
            let value = f32::from_bits(slot.load(Ordering::Relaxed)) * factor;
            slot.store(value.max(0.0).to_bits(), Ordering::Relaxed);
        }
    }
}

impl Default for LiveAudioAnalysis {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Default)]
struct AnalysisAccumulator {
    count: usize,
    target_count: usize,
    low_sq: f32,
    mid_sq: f32,
    high_sq: f32,
}

impl AnalysisAccumulator {
    fn new(sample_rate: f32, channels: usize) -> Self {
        Self {
            target_count: ((sample_rate.max(1.0) * channels.max(1) as f32) / 10.0) as usize,
            ..Self::default()
        }
    }

    fn push(&mut self, low: f32, mid: f32, high: f32, analysis: &LiveAudioAnalysis) {
        self.count += 1;
        self.low_sq += low * low;
        self.mid_sq += mid * mid;
        self.high_sq += high * high;
        if self.count >= self.target_count.max(32) {
            let count = self.count as f32;
            // Exponential compression keeps loud music below the saturation point:
            // quiet and loud bars still produce different visual energy instead of
            // pinning all three bands at 1.0 for most pop tracks.
            let level =
                |sum: f32, gain: f32| (1.0 - (-(sum / count).sqrt() * gain).exp()).clamp(0.0, 1.0);
            analysis.publish(
                level(self.low_sq, 5.8),
                level(self.mid_sq, 7.4),
                level(self.high_sq, 11.0),
            );
            *self = Self {
                target_count: self.target_count,
                ..Self::default()
            };
        }
    }

    fn reset(&mut self) {
        let target_count = self.target_count;
        *self = Self {
            target_count,
            ..Self::default()
        };
    }
}

struct EqSource<S> {
    input: S,
    shared: Arc<EqShared>,
    analysis: Option<(Arc<LiveAudioAnalysis>, AnalysisAccumulator)>,
    states: Vec<EqChannelState>,
    channel: usize,
    low_alpha: f32,
    high_alpha: f32,
}

impl<S> EqSource<S>
where
    S: rodio::Source,
{
    fn new(input: S, shared: Arc<EqShared>) -> Self {
        let channels = input.channels().get() as usize;
        let sample_rate = input.sample_rate().get() as f32;
        let dt = 1.0 / sample_rate.max(1.0);
        let low_alpha = dt / (1.0 / (2.0 * std::f32::consts::PI * 220.0) + dt);
        let high_alpha = (1.0 / (2.0 * std::f32::consts::PI * 3_800.0))
            / ((1.0 / (2.0 * std::f32::consts::PI * 3_800.0)) + dt);
        Self {
            input,
            shared,
            analysis: None,
            states: (0..channels.max(1))
                .map(|_| EqChannelState::new(sample_rate))
                .collect(),
            channel: 0,
            low_alpha,
            high_alpha,
        }
    }

    fn with_analysis(mut self, analysis: Arc<LiveAudioAnalysis>) -> Self {
        let sample_rate = self.input.sample_rate().get() as f32;
        let channels = self.input.channels().get() as usize;
        self.analysis = Some((analysis, AnalysisAccumulator::new(sample_rate, channels)));
        self
    }
}

impl<S> Iterator for EqSource<S>
where
    S: rodio::Source,
{
    type Item = rodio::Sample;

    fn next(&mut self) -> Option<Self::Item> {
        let input = self.input.next()?;
        if self.states.is_empty() {
            return Some(input);
        }
        let state = &mut self.states[self.channel];
        state.low += self.low_alpha * (input - state.low);
        let high = self.high_alpha * (state.high_out + input - state.previous_input);
        state.previous_input = input;
        state.high_out = high;
        let mid = input - state.low - high;
        if let Some((analysis, accumulator)) = self.analysis.as_mut() {
            accumulator.push(state.low, mid, high, analysis);
        }
        let gains = self.shared.gains();
        let preamp = f32::from_bits(self.shared.preamp.load(Ordering::Relaxed));
        let mut equalized = input;
        for (band, gain) in state.bands.iter_mut().zip(gains) {
            equalized = band.process(equalized, gain);
        }
        let output = (equalized * preamp).clamp(-1.0, 1.0);
        self.channel = (self.channel + 1) % self.states.len();
        Some(output)
    }
}

impl<S> rodio::Source for EqSource<S>
where
    S: rodio::Source,
{
    fn current_span_len(&self) -> Option<usize> {
        self.input.current_span_len()
    }

    fn channels(&self) -> rodio::ChannelCount {
        self.input.channels()
    }

    fn sample_rate(&self) -> rodio::SampleRate {
        self.input.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.input.total_duration()
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        let result = self.input.try_seek(pos);
        if result.is_ok() {
            for state in &mut self.states {
                state.reset();
            }
            if let Some((_, accumulator)) = self.analysis.as_mut() {
                accumulator.reset();
            }
            self.channel = 0;
        }
        result
    }
}

#[derive(Debug)]
pub enum PlayerCommand {
    Load { data: AudioData, generation: u64 },
    Pause,
    Resume,
    Stop,
    Seek { pos: f64, revision: u64 },
    Volume(f32),
    Speed(f32),
    Eq([f32; 10]),
    Preamp(f32),
    Crossfade { enabled: bool, seconds: f32 },
    SleepFade { seconds: f32 },
    CancelSleepFade,
    OutputDevice(Option<String>),
}

#[derive(Clone, Debug)]
pub enum PlayerEvent {
    Position {
        generation: u64,
        seek_revision: u64,
        position: f64,
        paused: bool,
        empty: bool,
    },
    Ended {
        generation: u64,
        seek_revision: u64,
    },
    OutputFailed,
    Error(String),
}

struct SharedPlaybackState {
    empty: AtomicBool,
}

const PLAYER_COMMAND_CAPACITY: usize = 64;
const PLAYER_EVENT_CAPACITY: usize = 128;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlayerQueueStats {
    pub commands_coalesced: u64,
    pub commands_refused: u64,
    pub events_coalesced: u64,
    pub events_dropped: u64,
}

#[derive(Default)]
struct QueueStatsAtomic {
    commands_coalesced: AtomicU64,
    commands_refused: AtomicU64,
    events_coalesced: AtomicU64,
    events_dropped: AtomicU64,
}

impl QueueStatsAtomic {
    fn snapshot(&self) -> PlayerQueueStats {
        PlayerQueueStats {
            commands_coalesced: self.commands_coalesced.load(Ordering::Relaxed),
            commands_refused: self.commands_refused.load(Ordering::Relaxed),
            events_coalesced: self.events_coalesced.load(Ordering::Relaxed),
            events_dropped: self.events_dropped.load(Ordering::Relaxed),
        }
    }
}

fn same_coalesced_control(slot: &PlayerCommand, next: &PlayerCommand) -> bool {
    matches!(
        (slot, next),
        (PlayerCommand::Volume(_), PlayerCommand::Volume(_))
            | (PlayerCommand::Seek { .. }, PlayerCommand::Seek { .. })
    )
}

struct PlayerCommandQueueInner {
    commands: VecDeque<PlayerCommand>,
    closed: bool,
}

struct PlayerCommandQueue {
    inner: Mutex<PlayerCommandQueueInner>,
    available: Condvar,
    stats: Arc<QueueStatsAtomic>,
}

impl PlayerCommandQueue {
    fn new(stats: Arc<QueueStatsAtomic>) -> Self {
        Self {
            inner: Mutex::new(PlayerCommandQueueInner {
                commands: VecDeque::new(),
                closed: false,
            }),
            available: Condvar::new(),
            stats,
        }
    }

    fn push(&self, command: PlayerCommand) -> bool {
        let mut inner = self.inner.lock().unwrap_or_else(|err| err.into_inner());
        if inner.closed {
            self.stats.commands_refused.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        if matches!(
            command,
            PlayerCommand::Volume(_) | PlayerCommand::Seek { .. }
        ) {
            if let Some(index) = inner
                .commands
                .iter()
                .position(|queued| same_coalesced_control(queued, &command))
            {
                inner.commands.remove(index);
                self.stats
                    .commands_coalesced
                    .fetch_add(1, Ordering::Relaxed);
            }
        }
        if inner.commands.len() >= PLAYER_COMMAND_CAPACITY {
            self.stats.commands_refused.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        inner.commands.push_back(command);
        self.available.notify_one();
        true
    }

    fn close(&self) {
        let mut inner = self.inner.lock().unwrap_or_else(|err| err.into_inner());
        inner.closed = true;
        self.available.notify_all();
    }

    fn is_closed(&self) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .closed
    }

    fn try_recv(&self) -> Option<PlayerCommand> {
        self.inner
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .commands
            .pop_front()
    }

    fn recv_timeout(&self, timeout: Duration) -> Option<PlayerCommand> {
        let deadline = Instant::now() + timeout;
        let mut inner = self.inner.lock().unwrap_or_else(|err| err.into_inner());
        loop {
            if let Some(command) = inner.commands.pop_front() {
                return Some(command);
            }
            if inner.closed {
                return None;
            }
            let now = Instant::now();
            if now >= deadline {
                return None;
            }
            let wait = deadline.saturating_duration_since(now);
            let (guard, timeout_result) = self
                .available
                .wait_timeout(inner, wait)
                .unwrap_or_else(|err| err.into_inner());
            inner = guard;
            if timeout_result.timed_out() {
                return None;
            }
        }
    }
}

struct PlayerCommandQueueCloseGuard(Arc<PlayerCommandQueue>);

impl Drop for PlayerCommandQueueCloseGuard {
    fn drop(&mut self) {
        self.0.close();
    }
}

struct PlayerEventQueue {
    inner: Mutex<VecDeque<PlayerEvent>>,
    stats: Arc<QueueStatsAtomic>,
}

impl PlayerEventQueue {
    fn new(stats: Arc<QueueStatsAtomic>) -> Self {
        Self {
            inner: Mutex::new(VecDeque::new()),
            stats,
        }
    }

    fn send(&self, event: PlayerEvent) {
        let mut inner = self.inner.lock().unwrap_or_else(|err| err.into_inner());
        if let PlayerEvent::Position {
            generation,
            seek_revision,
            ..
        } = event
        {
            let newer_position_exists = inner.iter().any(|queued| {
                matches!(
                    queued,
                    PlayerEvent::Position {
                        generation: queued_generation,
                        seek_revision: queued_revision,
                        ..
                    } if *queued_generation > generation
                        || (*queued_generation == generation && *queued_revision > seek_revision)
                )
            });
            if newer_position_exists {
                self.stats.events_dropped.fetch_add(1, Ordering::Relaxed);
                return;
            }
            let replace_index = inner.iter().position(|queued| {
                matches!(
                    queued,
                    PlayerEvent::Position {
                        generation: queued_generation,
                        seek_revision: queued_revision,
                        ..
                    } if *queued_generation < generation
                        || (*queued_generation == generation && *queued_revision <= seek_revision)
                )
            });
            if let Some(index) = replace_index {
                inner.remove(index);
                self.stats.events_coalesced.fetch_add(1, Ordering::Relaxed);
            }
        }
        if inner.len() >= PLAYER_EVENT_CAPACITY {
            if matches!(event, PlayerEvent::Position { .. }) {
                self.stats.events_dropped.fetch_add(1, Ordering::Relaxed);
                return;
            }
            let position_index = inner
                .iter()
                .position(|queued| matches!(queued, PlayerEvent::Position { .. }));
            if let Some(index) = position_index {
                inner.remove(index);
            } else {
                inner.pop_front();
            }
            self.stats.events_dropped.fetch_add(1, Ordering::Relaxed);
        }
        inner.push_back(event);
    }

    fn drain(&self) -> Vec<PlayerEvent> {
        let mut inner = self.inner.lock().unwrap_or_else(|err| err.into_inner());
        inner.drain(..).collect()
    }
}

pub struct PlayerHandle {
    commands: Arc<PlayerCommandQueue>,
    events: Arc<PlayerEventQueue>,
    queue_stats: Arc<QueueStatsAtomic>,
    analysis: Arc<LiveAudioAnalysis>,
    playback_state: Arc<SharedPlaybackState>,
    next_seek_revision: AtomicU64,
    worker: Mutex<Option<JoinHandle<()>>>,
    progressive_states: Mutex<Vec<Weak<ProgressiveState>>>,
}

impl PlayerHandle {
    pub fn new() -> Self {
        let queue_stats = Arc::new(QueueStatsAtomic::default());
        let commands = Arc::new(PlayerCommandQueue::new(Arc::clone(&queue_stats)));
        let events = Arc::new(PlayerEventQueue::new(Arc::clone(&queue_stats)));
        let analysis = Arc::new(LiveAudioAnalysis::new());
        let thread_analysis = Arc::clone(&analysis);
        let playback_state = Arc::new(SharedPlaybackState {
            empty: AtomicBool::new(true),
        });
        let thread_playback_state = Arc::clone(&playback_state);
        let thread_commands = Arc::clone(&commands);
        let thread_events = Arc::clone(&events);
        let worker = thread::Builder::new()
            .name("yf-player".into())
            .spawn(move || {
                let _close_guard = PlayerCommandQueueCloseGuard(Arc::clone(&thread_commands));
                player_thread(
                    thread_commands,
                    thread_events,
                    thread_analysis,
                    thread_playback_state,
                )
            })
            .ok();
        Self {
            commands,
            events,
            queue_stats,
            analysis,
            playback_state,
            next_seek_revision: AtomicU64::new(0),
            worker: Mutex::new(worker),
            progressive_states: Mutex::new(Vec::new()),
        }
    }

    pub fn live_bands(&self) -> (f32, f32, f32) {
        self.analysis.bands()
    }

    pub fn is_empty(&self) -> bool {
        self.playback_state.empty.load(Ordering::Relaxed)
    }

    pub fn live_pulse(&self) -> f32 {
        self.analysis.pulse()
    }

    pub fn queue_stats(&self) -> PlayerQueueStats {
        self.queue_stats.snapshot()
    }

    pub fn worker_finished(&self) -> bool {
        self.worker
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .as_ref()
            .is_none_or(JoinHandle::is_finished)
    }

    fn send_command(&self, command: PlayerCommand) -> bool {
        if self.worker_finished() {
            self.commands.close();
            return false;
        }
        self.commands.push(command)
    }

    /// Returns false when the bounded command queue is full or the worker is terminal.
    /// The UI additionally receives asynchronous output/error events for device failures;
    /// this synchronous rejection exists so control bursts cannot silently grow memory.
    pub fn load(&self, data: AudioData, generation: u64) -> bool {
        if let Some(state) = data.progressive_state() {
            let mut states = self
                .progressive_states
                .lock()
                .unwrap_or_else(|err| err.into_inner());
            states.retain(|state| state.strong_count() > 0);
            states.push(Arc::downgrade(&state));
        }
        self.send_command(PlayerCommand::Load { data, generation })
    }
    pub fn pause(&self) -> bool {
        self.send_command(PlayerCommand::Pause)
    }
    pub fn resume(&self) -> bool {
        self.send_command(PlayerCommand::Resume)
    }
    pub fn stop(&self) -> bool {
        self.send_command(PlayerCommand::Stop)
    }

    /// Returns the dispatched seek revision, or zero when the command was refused.
    /// Zero is never a valid revision, so callers must not acknowledge it as a seek ack.
    pub fn seek(&self, pos: f64) -> u64 {
        let revision = self.next_seek_revision.fetch_add(1, Ordering::Relaxed) + 1;
        if self.send_command(PlayerCommand::Seek { pos, revision }) {
            revision
        } else {
            0
        }
    }
    pub fn volume(&self, volume: f32) -> bool {
        self.send_command(PlayerCommand::Volume(volume))
    }
    pub fn speed(&self, speed: f32) -> bool {
        self.send_command(PlayerCommand::Speed(speed))
    }
    pub fn eq(&self, gains_db: [f32; 10]) -> bool {
        self.send_command(PlayerCommand::Eq(gains_db))
    }
    pub fn preamp(&self, gain: f32) -> bool {
        self.send_command(PlayerCommand::Preamp(gain))
    }
    pub fn crossfade(&self, enabled: bool, seconds: f32) -> bool {
        self.send_command(PlayerCommand::Crossfade { enabled, seconds })
    }
    pub fn sleep_fade(&self, seconds: f32) -> bool {
        self.send_command(PlayerCommand::SleepFade { seconds })
    }
    pub fn cancel_sleep_fade(&self) -> bool {
        self.send_command(PlayerCommand::CancelSleepFade)
    }
    pub fn output_device(&self, device: Option<String>) -> bool {
        self.send_command(PlayerCommand::OutputDevice(device))
    }
    pub fn drain_events(&self) -> Vec<PlayerEvent> {
        self.events.drain()
    }
}

pub fn output_devices() -> Vec<(String, bool)> {
    if let Ok(raw) = std::env::var("YANDEXFAST_TEST_OUTPUT_DEVICES") {
        return raw
            .split(';')
            .filter_map(|entry| {
                let (name, default) = entry.rsplit_once(',')?;
                let name = name.trim();
                if name.is_empty() {
                    None
                } else {
                    Some((name.to_string(), default.trim() == "1"))
                }
            })
            .collect();
    }
    let host = rodio::cpal::default_host();
    let default = host.default_output_device().and_then(|device| {
        device
            .description()
            .map(|description| description.name().to_string())
            .ok()
    });
    host.output_devices()
        .map(|devices| {
            devices
                .filter_map(|device| {
                    device
                        .description()
                        .map(|description| description.name().to_string())
                        .ok()
                })
                // ALSA exposes synthetic null sinks, duplicate PulseAudio aliases and
                // low-level plugin wrappers. They either cannot produce sound or are
                // indistinguishable technical duplicates in a user-facing picker.
                .filter(|name| {
                    let lower = name.to_lowercase();
                    !(lower.contains("discard all samples")
                        || lower == "pulseaudio sound server"
                        || lower.starts_with("rate converter plugin")
                        || lower.starts_with("plugin for channel")
                        || lower == "open sound system")
                })
                .fold(Vec::new(), |mut devices: Vec<(String, bool)>, name| {
                    if !devices.iter().any(|(existing, _)| existing == &name) {
                        let is_default = default.as_deref() == Some(name.as_str());
                        devices.push((name, is_default));
                    }
                    devices
                })
        })
        .unwrap_or_default()
}

fn stream_error_is_fatal(err: &rodio::cpal::Error) -> bool {
    use rodio::cpal::ErrorKind;
    match err.kind() {
        ErrorKind::DeviceBusy
        | ErrorKind::DeviceChanged
        | ErrorKind::RealtimeDenied
        | ErrorKind::Xrun => false,
        ErrorKind::DeviceNotAvailable
        | ErrorKind::HostUnavailable
        | ErrorKind::InvalidInput
        | ErrorKind::PermissionDenied
        | ErrorKind::ResourceExhausted
        | ErrorKind::StreamInvalidated
        | ErrorKind::UnsupportedConfig
        | ErrorKind::UnsupportedOperation
        | ErrorKind::BackendError
        | ErrorKind::Other => true,
        // cpal marks ErrorKind non_exhaustive; an unknown future kind is safer
        // to treat as fatal than to keep writing into a broken stream.
        _ => true,
    }
}

fn stream_error_callback(stream_failed: Arc<AtomicBool>) -> impl FnMut(rodio::cpal::Error) + Clone {
    move |err| {
        // PulseAudio/ALSA commonly report a transient startup underrun or a
        // denied realtime-priority promotion on the first stream. Neither one
        // invalidates playback, so rebuilding the sink and scaring the user is
        // worse than simply continuing with slightly higher latency. Fatal
        // errors only mark the stream here: player_thread first tries a silent
        // bounded rebuild from the in-memory/progressive source, and surfaces
        // OutputFailed only if that recovery also fails.
        if stream_error_is_fatal(&err) {
            stream_failed.store(true, Ordering::Relaxed);
        }
    }
}

fn open_music_sink(
    stream_failed: Arc<AtomicBool>,
    device_name: Option<&str>,
) -> Result<MixerDeviceSink, rodio::DeviceSinkError> {
    let selected = device_name.and_then(|name| {
        rodio::cpal::default_host()
            .output_devices()
            .ok()
            .and_then(|mut devices| {
                devices.find(|device| {
                    device
                        .description()
                        .map(|description| description.name().to_string())
                        .ok()
                        .as_deref()
                        == Some(name)
                })
            })
    });
    let builder = if let Some(device) = selected {
        DeviceSinkBuilder::from_device(device)
    } else {
        DeviceSinkBuilder::from_default_device()
    };
    let primary = builder
        .map(|builder| builder.with_error_callback(stream_error_callback(stream_failed.clone())))
        .and_then(|builder| {
            builder
                .with_buffer_size(rodio::cpal::BufferSize::Fixed(4096))
                .open_sink_or_fallback()
        });
    match primary {
        Ok(sink) => Ok(sink),
        Err(original_err) => {
            // `open_default_sink` would find another physical device, but drops
            // our fatal-error callback. Repeat that fallback manually so output
            // recovery also works when the first device disappears completely.
            let callback = stream_error_callback(stream_failed);
            let fallback = rodio::cpal::default_host()
                .output_devices()
                .ok()
                .into_iter()
                .flatten()
                .filter(|device| {
                    device
                        .description()
                        .map(|description| {
                            description.driver().is_some_and(|driver| driver != "null")
                        })
                        .unwrap_or(false)
                })
                .find_map(|device| {
                    DeviceSinkBuilder::from_device(device)
                        .ok()
                        .map(|builder| builder.with_error_callback(callback.clone()))
                        .and_then(|builder| {
                            builder
                                .with_buffer_size(rodio::cpal::BufferSize::Fixed(4096))
                                .open_sink_or_fallback()
                                .ok()
                        })
                });
            fallback.ok_or(original_err)
        }
    }
}

fn open_sink(
    events: &PlayerEventQueue,
    device_name: Option<&str>,
) -> Option<(MixerDeviceSink, Arc<AtomicBool>)> {
    let stream_failed = Arc::new(AtomicBool::new(false));
    // PulseAudio/PipeWire occasionally reports the very first stream as busy or
    // unavailable while its device connection is still being established. A
    // short bounded retry is cheaper than forcing the user to press play twice;
    // permanent failures still surface after less than half a second.
    for attempt in 0..3 {
        match open_music_sink(stream_failed.clone(), device_name) {
            Ok(mut sink) => {
                sink.log_on_drop(false);
                return Some((sink, stream_failed));
            }
            Err(err) => {
                if attempt < 2 {
                    std::thread::sleep(Duration::from_millis(90 + attempt as u64 * 90));
                    continue;
                }
                events.send(PlayerEvent::OutputFailed);
                let _ = err;
                return None;
            }
        }
    }
    None
}

const MAX_PCM_BUFFER_SAMPLES: usize = 44_100 * 2 * 5;
const PCM_PRODUCER_BATCH: usize = 512;

struct PcmBufferState {
    samples: VecDeque<f32>,
    capacity: usize,
    done: bool,
    stop: bool,
    seek_request: Option<Duration>,
    seek_generation: u64,
}

/// Decodes on a producer thread into a bounded PCM ring and never blocks the
/// cpal callback on network reads. Underruns emit silence instead of stalling
/// rodio's periodic access (seek/volume/pause) path.
struct BufferedPcmSource<S> {
    state: Arc<(Mutex<PcmBufferState>, Condvar)>,
    heartbeat: Arc<AtomicU64>,
    channels: ChannelCount,
    sample_rate: SampleRate,
    total_duration: Option<Duration>,
    seek_generation: u64,
    _source: std::marker::PhantomData<S>,
}

impl<S> BufferedPcmSource<S>
where
    S: rodio::Source<Item = rodio::Sample> + Send + 'static,
{
    fn new(source: S) -> Self {
        Self::new_with_capacity(source, MAX_PCM_BUFFER_SAMPLES)
    }

    fn heartbeat(&self) -> Arc<AtomicU64> {
        Arc::clone(&self.heartbeat)
    }

    fn new_with_capacity(mut source: S, capacity: usize) -> Self {
        let capacity = capacity.max(1);
        let heartbeat = Arc::new(AtomicU64::new(0));
        let channels = source.channels();
        let sample_rate = source.sample_rate();
        let total_duration = source.total_duration();
        let state = Arc::new((
            Mutex::new(PcmBufferState {
                samples: VecDeque::with_capacity(capacity.min(64 * 1024)),
                capacity,
                done: false,
                stop: false,
                seek_request: None,
                seek_generation: 0,
            }),
            Condvar::new(),
        ));
        let producer_state = Arc::clone(&state);
        let _ = thread::Builder::new()
            .name("yf-pcm-producer".into())
            .spawn(move || {
                let (lock, available) = &*producer_state;
                loop {
                    let pending_seek = {
                        let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                        if guard.stop {
                            break;
                        }
                        if let Some(seek) = guard.seek_request.take() {
                            guard.samples.clear();
                            Some(seek)
                        } else {
                            while guard.samples.len() >= guard.capacity
                                && guard.seek_request.is_none()
                                && !guard.stop
                            {
                                let (next, _) = available
                                    .wait_timeout(guard, Duration::from_millis(50))
                                    .unwrap_or_else(|e| e.into_inner());
                                guard = next;
                            }
                            if guard.stop {
                                break;
                            }
                            if let Some(seek) = guard.seek_request.take() {
                                guard.samples.clear();
                                Some(seek)
                            } else {
                                None
                            }
                        }
                    };
                    if let Some(position) = pending_seek {
                        let result = source.try_seek(position);
                        let (lock, available) = &*producer_state;
                        let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                        match result {
                            Ok(()) => {
                                guard.done = false;
                                available.notify_all();
                            }
                            Err(_) => {
                                guard.done = true;
                                guard.samples.clear();
                                available.notify_all();
                                break;
                            }
                        }
                        continue;
                    }

                    let room = {
                        let guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                        guard.capacity.saturating_sub(guard.samples.len())
                    };
                    if room == 0 {
                        continue;
                    }
                    let batch_limit = room.min(PCM_PRODUCER_BATCH);
                    let mut batch = Vec::with_capacity(batch_limit);
                    let mut reached_end = false;
                    for _ in 0..batch_limit {
                        match source.next() {
                            Some(sample) => batch.push(sample),
                            None => {
                                reached_end = true;
                                break;
                            }
                        }
                    }
                    let (lock, available) = &*producer_state;
                    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                    if guard.stop {
                        break;
                    }
                    if guard.seek_request.is_some() {
                        continue;
                    }
                    guard.samples.extend(batch);
                    if reached_end {
                        guard.done = true;
                        available.notify_all();
                        break;
                    }
                    available.notify_all();
                }
            });
        Self {
            state,
            heartbeat,
            channels,
            sample_rate,
            total_duration,
            seek_generation: 0,
            _source: std::marker::PhantomData,
        }
    }
}

impl<S> Iterator for BufferedPcmSource<S> {
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        self.heartbeat.fetch_add(1, Ordering::Relaxed);
        let (lock, _) = &*self.state;
        let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(sample) = guard.samples.pop_front() {
            return Some(sample);
        }
        if guard.done || guard.stop {
            None
        } else {
            // Keep the audio callback alive during a temporary network stall.
            Some(0.0)
        }
    }
}

impl<S> rodio::Source for BufferedPcmSource<S> {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        self.channels
    }
    fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }
    fn total_duration(&self) -> Option<Duration> {
        self.total_duration
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        let (lock, available) = &*self.state;
        let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        if guard.stop {
            return Err(SeekError::NotSupported {
                underlying_source: "pcm buffer stopped",
            });
        }
        self.seek_generation = self.seek_generation.wrapping_add(1).max(1);
        guard.seek_generation = self.seek_generation;
        guard.seek_request = Some(pos);
        guard.samples.clear();
        guard.done = false;
        available.notify_all();
        Ok(())
    }
}

impl<S> Drop for BufferedPcmSource<S> {
    fn drop(&mut self) {
        let (lock, available) = &*self.state;
        let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        guard.stop = true;
        guard.samples.clear();
        available.notify_all();
    }
}

#[derive(Clone, Copy)]
struct DecoderPlaybackConfig {
    volume: f32,
    speed: f32,
    fade: f32,
    seekable: bool,
}

struct PreparedDecoderPlayer {
    player: Arc<Player>,
    heartbeat: Arc<AtomicU64>,
}

fn prepare_decoder_player(
    sink: &MixerDeviceSink,
    data: AudioData,
    eq_shared: &Arc<EqShared>,
    analysis: &Arc<LiveAudioAnalysis>,
    config: DecoderPlaybackConfig,
) -> Result<PreparedDecoderPlayer, String> {
    let next_player = Arc::new(Player::connect_new(sink.mixer()));
    next_player.set_volume(config.volume * config.fade);
    next_player.set_speed(config.speed);
    let byte_len = data.byte_len();
    let memory_backed = matches!(data, AudioData::Memory(_));
    let builder = Decoder::builder().with_data(data);
    let builder = if let Some(byte_len) = byte_len {
        builder.with_byte_len(byte_len)
    } else {
        builder
    };
    // `with_byte_len` deliberately marks the source seekable so MP3 duration
    // probing can inspect the stream tail. That costs two extra HTTP Range
    // restarts before the first audible frame, so normal playback starts with a
    // sequential non-seekable decoder; a later user seek rebuilds it lazily in
    // seekable mode. Ordering matters because byte_len re-enables seeking.
    // Memory-backed chapters/resume/audio prefetch can probe cheaply and often
    // need an immediate resume seek, so only network progressive playback uses
    // the fast non-seekable first decoder.
    let builder = builder.with_seekable(config.seekable || memory_backed);
    builder
        .build()
        .map(|source| {
            let buffered = BufferedPcmSource::new(source);
            let heartbeat = buffered.heartbeat();
            next_player.append(
                EqSource::new(buffered, Arc::clone(eq_shared)).with_analysis(Arc::clone(analysis)),
            );
            PreparedDecoderPlayer {
                player: next_player,
                heartbeat,
            }
        })
        .map_err(|err| format!("Не удалось декодировать аудио: {err}"))
}

fn sleep_fade_scale(state: Option<(Instant, Duration)>) -> f32 {
    state
        .map(|(started, duration)| {
            let elapsed = started.elapsed().as_secs_f32();
            (1.0 - elapsed / duration.as_secs_f32().max(0.1)).clamp(0.0, 1.0)
        })
        .unwrap_or(1.0)
}

const SEEK_CONFIRM_TIMEOUT: Duration = Duration::from_millis(750);
const MAX_IN_FLIGHT_SEEK_WORKERS: usize = 2;
// PulseAudio/CPAL buffer periods can exceed 40 ms in software-rendered VMs;
// probe long enough to span at least one full callback period while staying
// bounded for a genuinely dead callback.
const CALLBACK_HEARTBEAT_PROBE: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SeekFailure {
    Timeout,
    CallbackStalled,
    Busy,
}

struct SeekCoordinator {
    in_flight: Arc<AtomicUsize>,
}

impl SeekCoordinator {
    fn new() -> Self {
        Self {
            in_flight: Arc::new(AtomicUsize::new(0)),
        }
    }

    #[cfg(test)]
    fn in_flight(&self) -> usize {
        self.in_flight.load(Ordering::Acquire)
    }

    fn try_acquire(&self) -> Option<SeekPermit> {
        loop {
            let current = self.in_flight.load(Ordering::Acquire);
            if current >= MAX_IN_FLIGHT_SEEK_WORKERS {
                return None;
            }
            if self
                .in_flight
                .compare_exchange_weak(current, current + 1, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                return Some(SeekPermit {
                    in_flight: Arc::clone(&self.in_flight),
                });
            }
        }
    }
}

struct SeekPermit {
    in_flight: Arc<AtomicUsize>,
}

impl Drop for SeekPermit {
    fn drop(&mut self) {
        self.in_flight.fetch_sub(1, Ordering::AcqRel);
    }
}

fn callback_heartbeat_alive(heartbeat: &Arc<AtomicU64>, wait: Duration) -> bool {
    let before = heartbeat.load(Ordering::Relaxed);
    let deadline = Instant::now() + wait;
    while Instant::now() < deadline {
        thread::sleep(Duration::from_millis(2));
        if heartbeat.load(Ordering::Relaxed) != before {
            return true;
        }
    }
    false
}

/// Run rodio's seek on a bounded helper worker and wait only a bounded time.
///
/// `rodio::Player::try_seek` waits for its audio callback to acknowledge the
/// seek. If the output callback stops without setting the stream error flag,
/// that wait is unbounded. This wrapper first checks the producer heartbeat
/// observed from the audio callback, caps the number of in-flight workers with
/// RAII permits, marks timed-out calls cancelled, and lets the player thread
/// keep ownership of all audio/UI state without blocking.
fn try_seek_with_timeout(
    player: &Arc<Player>,
    pos: Duration,
    timeout: Duration,
    heartbeat: Option<&Arc<AtomicU64>>,
    player_age: Option<Duration>,
    coordinator: &SeekCoordinator,
) -> Result<Result<(), SeekError>, SeekFailure> {
    // A freshly connected player may not have reached its first PulseAudio/CPAL
    // callback yet. Give that startup window the bounded worker timeout instead
    // of rejecting a healthy resume seek on the preflight probe.
    let startup_grace = player_age.is_some_and(|age| age < Duration::from_millis(500));
    if !startup_grace {
        if let Some(heartbeat) = heartbeat {
            if !callback_heartbeat_alive(heartbeat, CALLBACK_HEARTBEAT_PROBE) {
                return Err(SeekFailure::CallbackStalled);
            }
        }
    }
    let permit = coordinator.try_acquire().ok_or(SeekFailure::Busy)?;
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let player = Arc::clone(player);
    let cancelled = Arc::new(AtomicBool::new(false));
    let worker_cancelled = Arc::clone(&cancelled);
    let spawn = thread::Builder::new()
        .name("yf-seek".into())
        .spawn(move || {
            let result = if worker_cancelled.load(Ordering::Acquire) {
                Ok(())
            } else {
                player.try_seek(pos)
            };
            let _ = tx.send(result);
            drop(permit);
        });
    if spawn.is_err() {
        return Err(SeekFailure::Busy);
    }
    match rx.recv_timeout(timeout) {
        Ok(result) => Ok(result),
        Err(_) => {
            cancelled.store(true, Ordering::Release);
            Err(SeekFailure::Timeout)
        }
    }
}

fn player_thread(
    rx: Arc<PlayerCommandQueue>,
    events: Arc<PlayerEventQueue>,
    analysis: Arc<LiveAudioAnalysis>,
    playback_state: Arc<SharedPlaybackState>,
) {
    let mut sink: Option<(MixerDeviceSink, Arc<AtomicBool>)> = None;
    let mut player: Option<Arc<Player>> = None;
    let mut player_heartbeat: Option<Arc<AtomicU64>> = None;
    let mut player_started_at: Option<Instant> = None;
    let seek_coordinator = SeekCoordinator::new();
    let mut fading_out: Vec<(Arc<Player>, f32)> = Vec::new();
    let mut active_fade = 1.0_f32;
    let mut crossfade_enabled = true;
    let mut crossfade_seconds = 0.7_f32;
    let mut generation = 0_u64;
    let mut seek_revision = 0_u64;
    let mut was_empty = true;
    let mut player_seekable = false;
    let mut volume = 0.82_f32;
    let mut speed = 1.0_f32;
    let eq_shared = Arc::new(EqShared::new());
    let mut output_device: Option<String> = None;
    let mut output_dirty = false;
    let mut current_audio: Option<(AudioData, u64)> = None;
    let mut output_recovery_attempts = 0_u8;
    let mut last_position_state: Option<(u64, u64, bool, bool, u64)> = None;
    let mut sleep_fade: Option<(Instant, Duration)> = None;
    let mut pending_commands = std::collections::VecDeque::new();

    loop {
        if rx.is_closed() {
            return;
        }
        if sink
            .as_ref()
            .is_some_and(|(_, failed)| failed.load(Ordering::Relaxed))
        {
            let failed_position = player
                .as_ref()
                .map(|player| player.get_pos().as_secs_f64())
                .unwrap_or(0.0);
            let failed_paused = player
                .as_ref()
                .map(|player| player.is_paused())
                .unwrap_or(true);
            let failed_empty = player.as_ref().map(|player| player.empty()).unwrap_or(true);
            player.take();
            player_heartbeat = None;
            player_started_at = None;
            for (old_player, _) in fading_out.drain(..) {
                old_player.stop();
            }
            sink = None;

            if !failed_empty {
                // Do not emit a misleading Ended event if recovery fails.
                was_empty = true;
                let recovery = current_audio.as_ref().and_then(|(data, audio_generation)| {
                    if *audio_generation == generation {
                        data.try_clone_with_restart()
                    } else {
                        None
                    }
                });
                if output_recovery_attempts >= 2 {
                    events.send(PlayerEvent::OutputFailed);
                } else if let Some(data) = recovery {
                    output_recovery_attempts += 1;
                    sink = open_sink(&events, output_device.as_deref());
                    if let Some((recovered_sink, _)) = sink.as_ref() {
                        let recovery_seekable =
                            failed_position > 0.15 || matches!(data, AudioData::Memory(_));
                        match prepare_decoder_player(
                            recovered_sink,
                            data,
                            &eq_shared,
                            &analysis,
                            DecoderPlaybackConfig {
                                volume,
                                speed,
                                fade: active_fade * sleep_fade_scale(sleep_fade),
                                seekable: recovery_seekable,
                            },
                        ) {
                            Ok(recovered) => {
                                let recovered_player = recovered.player;
                                let recovered_heartbeat = recovered.heartbeat;
                                let mut recovery_seek_ok = true;
                                if failed_position > 0.15 {
                                    recovery_seek_ok = matches!(
                                        try_seek_with_timeout(
                                            &recovered_player,
                                            Duration::from_secs_f64(failed_position),
                                            SEEK_CONFIRM_TIMEOUT,
                                            // A freshly connected player has not been
                                            // polled by the callback yet; the bounded
                                            // worker timeout protects this seek instead.
                                            None,
                                            None,
                                            &seek_coordinator,
                                        ),
                                        Ok(Ok(()))
                                    );
                                    if !recovery_seek_ok {
                                        events.send(PlayerEvent::Error(
                                            "Не удалось восстановить позицию после смены аудиоустройства"
                                                .into(),
                                        ));
                                    }
                                }
                                if failed_paused {
                                    recovered_player.pause();
                                } else {
                                    recovered_player.play();
                                }
                                was_empty = false;
                                player_seekable = recovery_seekable && recovery_seek_ok;
                                player_heartbeat = Some(recovered_heartbeat);
                                player_started_at = Some(Instant::now());
                                player = Some(recovered_player);
                            }
                            Err(err) => {
                                current_audio = None;
                                events.send(PlayerEvent::Error(err));
                            }
                        }
                    }
                } else {
                    events.send(PlayerEvent::OutputFailed);
                }
            }
        }

        while let Some(cmd) = pending_commands.pop_front().or_else(|| rx.try_recv()) {
            match cmd {
                PlayerCommand::Load {
                    data,
                    generation: gen,
                } => {
                    generation = gen;
                    output_recovery_attempts = 0;
                    if sink.is_none() || output_dirty {
                        sink = open_sink(&events, output_device.as_deref());
                        output_dirty = false;
                    }
                    let Some((sink, _)) = sink.as_ref() else {
                        continue;
                    };

                    let decode_data = match data.try_clone_with_restart() {
                        Some(clone) => {
                            // Keep the primary progressive reader outside the decoder. It
                            // keeps the network worker alive, while decoder and any output
                            // recovery use independent secondary cursors over the same RAM.
                            current_audio = Some((data, gen));
                            clone
                        }
                        None => {
                            current_audio = None;
                            data
                        }
                    };
                    let previous_player = player.take();
                    let has_overlap = crossfade_enabled && previous_player.is_some();
                    if let Some(previous) = previous_player {
                        if crossfade_enabled {
                            previous.set_volume(volume * 0.62 * sleep_fade_scale(sleep_fade));
                            fading_out.push((previous, 0.62));
                        }
                    }
                    active_fade = if has_overlap { 0.18 } else { 1.0 };
                    let decoder_seekable = matches!(decode_data, AudioData::Memory(_));
                    match prepare_decoder_player(
                        sink,
                        decode_data,
                        &eq_shared,
                        &analysis,
                        DecoderPlaybackConfig {
                            volume,
                            speed,
                            fade: active_fade * sleep_fade_scale(sleep_fade),
                            seekable: false,
                        },
                    ) {
                        Ok(prepared) => {
                            let next_player = prepared.player;
                            player_heartbeat = Some(prepared.heartbeat);
                            player_started_at = Some(Instant::now());
                            next_player.play();
                            playback_state.empty.store(false, Ordering::Relaxed);
                            was_empty = false;
                            player_seekable = decoder_seekable;
                            player = Some(next_player);
                        }
                        Err(err) => {
                            player = None;
                            player_heartbeat = None;
                            player_started_at = None;
                            player_seekable = false;
                            current_audio = None;
                            events.send(PlayerEvent::Error(err));
                        }
                    }
                }
                PlayerCommand::Pause => {
                    if let Some(player) = player.as_ref() {
                        player.pause();
                    }
                }
                PlayerCommand::Resume => {
                    if let Some(player) = player.as_ref() {
                        player.play();
                    }
                }
                PlayerCommand::Stop => {
                    current_audio = None;
                    output_recovery_attempts = 0;
                    if let Some(player) = player.take() {
                        player.stop();
                    }
                    player_heartbeat = None;
                    player_started_at = None;
                    playback_state.empty.store(true, Ordering::Relaxed);
                    player_seekable = false;
                    for (player, _) in fading_out.drain(..) {
                        player.stop();
                    }
                }
                PlayerCommand::Seek { pos, revision } => {
                    seek_revision = revision;
                    let seek_position = Duration::from_secs_f64(pos.max(0.0));
                    // Symphonia can physically seek a ReadSeekSource even when it was
                    // reported as forward-only during probing; such a seek is unreliable
                    // for MP3 and can end the stream. Track how the active decoder was
                    // built instead of trusting try_seek to reject non-seekable mode.
                    let mut skip_rebuild = false;
                    let direct_error = if player_seekable {
                        player.as_ref().and_then(|player| {
                            if player.empty() {
                                // rodio returns Ok(()) for seeks on an empty player.
                                return Some("empty player".to_string());
                            }
                            let heartbeat = if player.is_paused() {
                                None
                            } else {
                                player_heartbeat.as_ref()
                            };
                            match try_seek_with_timeout(
                                player,
                                seek_position,
                                SEEK_CONFIRM_TIMEOUT,
                                heartbeat,
                                player_started_at.map(|started| started.elapsed()),
                                &seek_coordinator,
                            ) {
                                Ok(Ok(())) => None,
                                Ok(Err(err)) => Some(err.to_string()),
                                Err(SeekFailure::Timeout | SeekFailure::CallbackStalled) => {
                                    events.send(PlayerEvent::Error(
                                        "Перемотка не подтверждена аудиовыходом (таймаут)".into(),
                                    ));
                                    if let Some((_, failed)) = sink.as_ref() {
                                        failed.store(true, Ordering::Relaxed);
                                    }
                                    skip_rebuild = true;
                                    None
                                }
                                Err(SeekFailure::Busy) => {
                                    events.send(PlayerEvent::Error(
                                        "Предыдущая перемотка ещё ожидает подтверждения аудиовыхода"
                                            .into(),
                                    ));
                                    skip_rebuild = true;
                                    None
                                }
                            }
                        })
                    } else {
                        player.as_ref().map(|_| "sequential decoder".to_string())
                    };
                    if !skip_rebuild {
                        if let Some(original_error) = direct_error {
                            // The first decoder is intentionally non-seekable for fast startup.
                            // Rebuild it lazily only when the user actually seeks: the seekable
                            // probe costs extra Range requests, but now it is off the critical
                            // play path and the old player keeps sounding during the rebuild.
                            let was_paused = player
                                .as_ref()
                                .map(|player| player.is_paused())
                                .unwrap_or(true);
                            // Stop the old decoder before moving the shared progressive
                            // buffer for a seekable rebuild. This prevents two active
                            // readers from thrashing the shared restart target.
                            if let Some(old_player) = player.take() {
                                old_player.stop();
                            }
                            let recovery =
                                current_audio.as_ref().and_then(|(data, audio_generation)| {
                                    if *audio_generation == generation {
                                        data.try_clone_with_restart()
                                    } else {
                                        None
                                    }
                                });
                            let recovery_available = recovery.is_some();
                            let mut rebuilt = false;
                            if let (Some(data), Some((seek_sink, _))) = (recovery, sink.as_ref()) {
                                match prepare_decoder_player(
                                    seek_sink,
                                    data,
                                    &eq_shared,
                                    &analysis,
                                    DecoderPlaybackConfig {
                                        volume,
                                        speed,
                                        fade: active_fade * sleep_fade_scale(sleep_fade),
                                        seekable: true,
                                    },
                                ) {
                                    Ok(prepared) => {
                                        let seek_player = prepared.player;
                                        let seek_heartbeat = prepared.heartbeat;
                                        match try_seek_with_timeout(
                                            &seek_player,
                                            seek_position,
                                            SEEK_CONFIRM_TIMEOUT,
                                            // New rebuild player is not playing yet; do not
                                            // reject it on the pre-play heartbeat probe.
                                            None,
                                            None,
                                            &seek_coordinator,
                                        ) {
                                            Ok(Ok(())) => {
                                                if was_paused {
                                                    seek_player.pause();
                                                } else {
                                                    seek_player.play();
                                                }
                                                if let Some(old_player) = player.take() {
                                                    old_player.stop();
                                                }
                                                was_empty = false;
                                                player_seekable = true;
                                                player_heartbeat = Some(seek_heartbeat);
                                                player_started_at = Some(Instant::now());
                                                player = Some(seek_player);
                                                rebuilt = true;
                                            }
                                            Ok(Err(err)) => {
                                                seek_player.stop();
                                                events.send(PlayerEvent::Error(format!(
                                                    "Seek не поддержан потоком: {err}"
                                                )));
                                            }
                                            Err(SeekFailure::Busy) => {
                                                seek_player.stop();
                                                events.send(PlayerEvent::Error(
                                                "Предыдущая перемотка ещё ожидает подтверждения аудиовыхода"
                                                    .into(),
                                            ));
                                            }
                                            Err(
                                                SeekFailure::Timeout | SeekFailure::CallbackStalled,
                                            ) => {
                                                seek_player.stop();
                                                events.send(PlayerEvent::Error(
                                                "Перемотка не подтверждена аудиовыходом (таймаут)"
                                                    .into(),
                                            ));
                                                if let Some((_, failed)) = sink.as_ref() {
                                                    failed.store(true, Ordering::Relaxed);
                                                }
                                            }
                                        }
                                    }
                                    Err(err) => {
                                        events.send(PlayerEvent::Error(err));
                                    }
                                }
                            }
                            if !rebuilt && player.is_some() {
                                // Если decoder уже сообщил конкретную ошибку, а rebuild даже не
                                // мог начаться (нет живого source/output), показываем исходную
                                // понятную причину вместо молчаливого отказа.
                                if !recovery_available || sink.is_none() {
                                    events.send(PlayerEvent::Error(format!(
                                        "Seek не поддержан потоком: {original_error}"
                                    )));
                                }
                            }
                        }
                    }
                }
                PlayerCommand::Volume(v) => {
                    volume = if v.is_finite() {
                        v.clamp(0.0, 1.0)
                    } else {
                        volume
                    };
                    if let Some(player) = player.as_ref() {
                        player.set_volume(volume * active_fade * sleep_fade_scale(sleep_fade));
                    }
                }
                PlayerCommand::Speed(value) => {
                    speed = value.clamp(0.5, 2.5);
                    if let Some(player) = player.as_ref() {
                        player.set_speed(speed);
                    }
                }
                PlayerCommand::Eq(gains) => {
                    eq_shared.set_bands_db(&gains);
                }
                PlayerCommand::Preamp(gain) => {
                    eq_shared.set_preamp(gain);
                }
                PlayerCommand::Crossfade { enabled, seconds } => {
                    crossfade_enabled = enabled;
                    crossfade_seconds = seconds.clamp(0.4, 6.0);
                }
                PlayerCommand::SleepFade { seconds } => {
                    let seconds = seconds.clamp(1.0, 90.0);
                    sleep_fade = Some((Instant::now(), Duration::from_secs_f32(seconds)));
                    if let Some(player) = player.as_ref() {
                        player.set_volume(volume * active_fade * sleep_fade_scale(sleep_fade));
                    }
                }
                PlayerCommand::CancelSleepFade => {
                    sleep_fade = None;
                    if let Some(player) = player.as_ref() {
                        player.set_volume(volume * active_fade * sleep_fade_scale(sleep_fade));
                    }
                }
                PlayerCommand::OutputDevice(device) => {
                    if output_device != device {
                        output_device = device;
                        output_dirty = true;
                        output_recovery_attempts = 0;
                    }
                }
            }
        }

        let fade_step = (0.12 / crossfade_seconds.max(0.4)).clamp(0.015, 0.3);
        if active_fade < 1.0 {
            active_fade = (active_fade + fade_step).min(1.0);
            if let Some(player) = player.as_ref() {
                player.set_volume(volume * active_fade * sleep_fade_scale(sleep_fade));
            }
        }
        if let Some((started, duration)) = sleep_fade {
            if started.elapsed() >= duration {
                sleep_fade = None;
            }
            if let Some(player) = player.as_ref() {
                player.set_volume(volume * active_fade * sleep_fade_scale(sleep_fade));
            }
        }
        let mut still_fading = Vec::with_capacity(fading_out.len());
        for (old_player, mut fade) in fading_out.drain(..) {
            fade -= fade_step;
            if fade <= 0.0 || old_player.empty() {
                old_player.stop();
            } else {
                old_player.set_volume(volume * fade * sleep_fade_scale(sleep_fade));
                still_fading.push((old_player, fade));
            }
        }
        fading_out = still_fading;

        let (empty, paused, position) = if let Some(player) = player.as_ref() {
            (
                player.empty(),
                player.is_paused(),
                player.get_pos().as_secs_f64(),
            )
        } else {
            (true, true, 0.0)
        };
        playback_state.empty.store(empty, Ordering::Relaxed);
        if paused || empty {
            analysis.decay(if empty { 0.72 } else { 0.9 });
        }
        // В паузе и в пустом плеере позиция не меняется, поэтому незачем
        // отправлять одинаковые Position-события 8 раз в секунду. Во время
        // воспроизведения quantize до 100 мс сохраняет плавность UI, но убирает
        // лишние сообщения между двумя соседними sampling-точками rodio.
        let position_ticks = (position * 10.0).round() as u64;
        let position_state = (generation, seek_revision, empty, paused, position_ticks);
        if last_position_state != Some(position_state) {
            last_position_state = Some(position_state);
            events.send(PlayerEvent::Position {
                generation,
                seek_revision,
                position,
                paused,
                empty,
            });
        }
        if !was_empty && empty {
            events.send(PlayerEvent::Ended {
                generation,
                seek_revision,
            });
        }
        was_empty = empty;
        let playback_busy = player
            .as_ref()
            .is_some_and(|player| !player.empty() && !player.is_paused())
            || active_fade < 1.0
            || sleep_fade.is_some()
            || !fading_out.is_empty();
        // recv_timeout вместо sleep позволяет команде Play/Pause разбудить поток
        // сразу, хотя idle-опрос событий стал реже. Команду нельзя терять:
        // recv_timeout уже достал её из канала, поэтому возвращаем в локальную
        // очередь и обрабатываем первой на следующей итерации.
        if let Some(command) =
            rx.recv_timeout(Duration::from_millis(if playback_busy { 120 } else { 360 }))
        {
            pending_commands.push_back(command);
        }
        if rx.is_closed() {
            return;
        }
    }
}

impl Drop for PlayerHandle {
    fn drop(&mut self) {
        self.commands.close();
        for state in self
            .progressive_states
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .drain(..)
        {
            if let Some(state) = state.upgrade() {
                state.cancel.store(true, Ordering::Relaxed);
                state.available.notify_all();
            }
        }
        let worker = self
            .worker
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .take();
        if let Some(worker) = worker {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rodio::Source;
    use std::num::{NonZeroU16, NonZeroU32};
    use std::sync::mpsc::{channel, Receiver};

    #[test]
    fn seek_command_revisions_are_monotonic() {
        let player = PlayerHandle::new();
        let first = player.seek(1.0);
        let second = player.seek(2.0);
        assert!(first > 0);
        assert!(second > first);
    }

    #[test]
    fn command_queue_latest_wins_preserves_transport_causality() {
        let stats = Arc::new(QueueStatsAtomic::default());
        let queue = PlayerCommandQueue::new(stats);
        assert!(queue.push(PlayerCommand::Pause));
        assert!(queue.push(PlayerCommand::Volume(0.1)));
        assert!(queue.push(PlayerCommand::Seek {
            pos: 1.0,
            revision: 1
        }));
        assert!(queue.push(PlayerCommand::Volume(0.9)));
        assert!(queue.push(PlayerCommand::Resume));
        assert!(queue.push(PlayerCommand::Seek {
            pos: 8.0,
            revision: 2
        }));

        assert!(matches!(queue.try_recv(), Some(PlayerCommand::Pause)));
        match queue.try_recv() {
            Some(PlayerCommand::Volume(value)) => assert_eq!(value, 0.9),
            other => panic!("unexpected command: {other:?}"),
        }
        assert!(matches!(queue.try_recv(), Some(PlayerCommand::Resume)));
        match queue.try_recv() {
            Some(PlayerCommand::Seek { pos, revision }) => {
                assert_eq!(pos, 8.0);
                assert_eq!(revision, 2);
            }
            other => panic!("unexpected command: {other:?}"),
        }
        assert!(queue.try_recv().is_none());
        assert_eq!(queue.stats.snapshot().commands_coalesced, 2);
    }

    #[test]
    fn command_queue_is_bounded_but_still_accepts_latest_control_replacement() {
        let stats = Arc::new(QueueStatsAtomic::default());
        let queue = PlayerCommandQueue::new(stats);
        assert!(queue.push(PlayerCommand::Volume(0.2)));
        for _ in 1..PLAYER_COMMAND_CAPACITY {
            assert!(queue.push(PlayerCommand::Pause));
        }
        assert!(!queue.push(PlayerCommand::Resume));
        assert!(queue.push(PlayerCommand::Volume(0.8)));
        let snapshot = queue.stats.snapshot();
        assert_eq!(snapshot.commands_refused, 1);
        assert_eq!(snapshot.commands_coalesced, 1);
    }

    #[test]
    fn closed_command_queue_refuses_commands_and_seek_ack_is_zero() {
        let player = PlayerHandle::new();
        player.commands.close();
        assert!(!player.pause());
        assert_eq!(player.seek(4.0), 0);
        assert!(player.queue_stats().commands_refused >= 2);
    }

    #[test]
    fn player_drop_closes_and_joins_idle_worker_promptly() {
        let started = Instant::now();
        {
            let player = PlayerHandle::new();
            assert!(!player.worker_finished());
        }
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "player worker drop/join exceeded 2s"
        );
    }

    #[test]
    fn event_queue_coalesces_position_updates_and_preserves_errors() {
        let stats = Arc::new(QueueStatsAtomic::default());
        let events = PlayerEventQueue::new(stats);
        events.send(PlayerEvent::Position {
            generation: 1,
            seek_revision: 1,
            position: 1.0,
            paused: false,
            empty: false,
        });
        events.send(PlayerEvent::Error("synthetic failure".into()));
        events.send(PlayerEvent::Position {
            generation: 1,
            seek_revision: 2,
            position: 8.0,
            paused: false,
            empty: false,
        });
        let drained = events.drain();
        assert_eq!(drained.len(), 2);
        assert!(matches!(drained[0], PlayerEvent::Error(_)));
        match &drained[1] {
            PlayerEvent::Position {
                position,
                seek_revision,
                ..
            } => {
                assert_eq!(*position, 8.0);
                assert_eq!(*seek_revision, 2);
            }
            other => panic!("unexpected event: {other:?}"),
        }
        assert_eq!(events.stats.snapshot().events_coalesced, 1);
    }

    #[test]
    fn transient_stream_errors_do_not_invalidate_output() {
        use rodio::cpal::{Error, ErrorKind};
        assert!(!stream_error_is_fatal(&Error::new(ErrorKind::Xrun)));
        assert!(!stream_error_is_fatal(&Error::new(
            ErrorKind::RealtimeDenied
        )));
        assert!(!stream_error_is_fatal(&Error::new(
            ErrorKind::DeviceChanged
        )));
        assert!(stream_error_is_fatal(&Error::new(
            ErrorKind::DeviceNotAvailable
        )));
        assert!(stream_error_is_fatal(&Error::new(
            ErrorKind::StreamInvalidated
        )));
    }

    struct ChunkedReader {
        rx: Receiver<Vec<u8>>,
        current: std::collections::VecDeque<u8>,
    }

    impl Read for ChunkedReader {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            while self.current.is_empty() {
                match self.rx.recv() {
                    Ok(chunk) => self.current.extend(chunk),
                    Err(_) => return Ok(0),
                }
            }
            let count = self.current.len().min(buf.len());
            for slot in &mut buf[..count] {
                *slot = self.current.pop_front().unwrap();
            }
            Ok(count)
        }
    }

    fn wait_until(mut ready: impl FnMut() -> bool) {
        for _ in 0..50 {
            if ready() {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("condition was not reached");
    }

    #[test]
    fn progressive_reader_reads_prefix_and_seeks_back_before_completion() {
        let (tx, rx) = channel();
        let mut reader = ProgressiveReader::new(
            ChunkedReader {
                rx,
                current: Default::default(),
            },
            Some(5),
        );
        tx.send(b"he".to_vec()).unwrap();
        wait_until(|| {
            reader
                .state
                .inner
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .bytes
                .len()
                >= 2
        });

        let mut buf = [0; 2];
        reader.read_exact(&mut buf).unwrap();
        assert_eq!(&buf, b"he");
        assert_eq!(reader.seek(SeekFrom::Start(0)).unwrap(), 0);
        reader.read_exact(&mut buf).unwrap();
        assert_eq!(&buf, b"he");
        assert_eq!(reader.buffered_fraction(), Some(0.4));

        tx.send(b"llo".to_vec()).unwrap();
        drop(tx);
        let mut rest = Vec::new();
        reader.read_to_end(&mut rest).unwrap();
        assert_eq!(&rest, b"llo");
        wait_until(|| reader.buffered_fraction() == Some(1.0));
    }

    #[test]
    fn eq_flat_preset_is_bit_transparent_and_bass_preset_changes_signal() {
        let pcm = vec![0.1_f32, -0.2, 0.3, -0.1, 0.05, -0.03];
        let make_source = || {
            rodio::buffer::SamplesBuffer::new(
                NonZeroU16::new(1).unwrap(),
                NonZeroU32::new(44_100).unwrap(),
                pcm.clone(),
            )
        };

        let flat_shared = Arc::new(EqShared::new());
        flat_shared.set_bands_db(&[0.0; 10]);
        let flat: Vec<f32> = EqSource::new(make_source(), flat_shared).collect();
        assert!(flat
            .iter()
            .zip(&pcm)
            .all(|(processed, original)| { (processed - original).abs() < 0.000_01 }));

        let bass_shared = Arc::new(EqShared::new());
        bass_shared.set_bands_db(&[4.0, 4.5, 4.5, 2.5, 0.5, -2.0, -4.0, -5.0, -5.5, -5.5]);
        let bass: Vec<f32> = EqSource::new(make_source(), bass_shared).collect();
        assert_eq!(bass.len(), pcm.len());
        assert!(bass
            .iter()
            .zip(&pcm)
            .any(|(processed, original)| { (processed - original).abs() > 0.0001 }));

        let half_shared = Arc::new(EqShared::new());
        half_shared.set_bands_db(&[0.0; 10]);
        half_shared.set_preamp(0.5);
        let half: Vec<f32> = EqSource::new(make_source(), half_shared).collect();
        assert!(half
            .iter()
            .zip(&pcm)
            .all(|(processed, original)| { (processed - original * 0.5).abs() < 0.000_01 }));
    }

    #[test]
    fn canonical_bass_boost_shapes_low_and_high_bands() {
        let rate = 44_100_usize;
        let rms_at = |frequency: f32| {
            let samples = (0..rate / 2)
                .map(|index| {
                    (index as f32 / rate as f32 * frequency * std::f32::consts::TAU).sin() * 0.2
                })
                .collect::<Vec<_>>();
            let source = rodio::buffer::SamplesBuffer::new(
                NonZeroU16::new(1).unwrap(),
                NonZeroU32::new(rate as u32).unwrap(),
                samples,
            );
            let shared = Arc::new(EqShared::new());
            shared.set_bands_db(&[4.0, 4.5, 4.5, 2.5, 0.5, -2.0, -4.0, -5.0, -5.5, -5.5]);
            let output: Vec<f32> = EqSource::new(source, shared).collect();
            let skip = output.len() / 4;
            let energy = output[skip..]
                .iter()
                .map(|sample| sample * sample)
                .sum::<f32>()
                / (output.len() - skip) as f32;
            energy.sqrt()
        };

        let low = rms_at(90.0);
        let high = rms_at(6_000.0);
        assert!(low > 0.165, "low RMS: {low}");
        assert!(high < 0.085, "high RMS: {high}");
    }

    #[test]
    fn peaking_band_applies_nominal_not_doubled_db_gain() {
        let rate = 44_100_usize;
        let render = |db: f32| {
            let samples = (0..rate)
                .map(|i| (i as f32 / rate as f32 * 1000.0 * std::f32::consts::TAU).sin() * 0.2)
                .collect::<Vec<_>>();
            let source = rodio::buffer::SamplesBuffer::new(
                NonZeroU16::new(1).unwrap(),
                NonZeroU32::new(rate as u32).unwrap(),
                samples,
            );
            let shared = Arc::new(EqShared::new());
            let mut bands = [0.0; 10];
            bands[4] = db;
            shared.set_bands_db(&bands);
            let out: Vec<f32> = EqSource::new(source, shared).collect();
            let skip = out.len() / 2;
            (out[skip..].iter().map(|s| s * s).sum::<f32>() / (out.len() - skip) as f32).sqrt()
        };
        let flat = render(0.0);
        let boosted = render(6.0);
        let ratio = boosted / flat;
        assert!(
            (ratio - 10.0_f32.powf(6.0 / 20.0)).abs() < 0.08,
            "expected ~+6 dB (1.995), got ratio {ratio}"
        );
    }

    #[test]
    fn live_analysis_separates_low_and_high_frequency_energy() {
        let rate = 44_100_usize;
        let analyze = |frequency: f32| {
            let samples = (0..rate / 4)
                .map(|index| {
                    (index as f32 / rate as f32 * frequency * std::f32::consts::TAU).sin() * 0.42
                })
                .collect::<Vec<_>>();
            let source = rodio::buffer::SamplesBuffer::new(
                NonZeroU16::new(1).unwrap(),
                NonZeroU32::new(rate as u32).unwrap(),
                samples,
            );
            let shared = Arc::new(EqShared::new());
            let analysis = Arc::new(LiveAudioAnalysis::new());
            let _: Vec<f32> = EqSource::new(source, shared)
                .with_analysis(Arc::clone(&analysis))
                .collect();
            analysis.bands()
        };

        let low = analyze(90.0);
        let high = analyze(6_000.0);
        assert!(low.0 > low.2, "low bands: {low:?}");
        assert!(high.2 > high.0, "high bands: {high:?}");
    }

    #[test]
    fn live_analysis_pulse_follows_onsets_and_decays() {
        let analysis = LiveAudioAnalysis::new();
        analysis.publish(0.0, 0.0, 0.0);
        assert_eq!(analysis.pulse(), 0.0);
        analysis.publish(0.8, 0.1, 0.0);
        let attack = analysis.pulse();
        assert!(attack > 0.25, "attack pulse: {attack}");
        for _ in 0..6 {
            analysis.publish(0.8, 0.1, 0.0);
        }
        assert!(analysis.pulse() < attack);
        analysis.decay(0.0);
        assert_eq!(analysis.pulse(), 0.0);
    }

    fn synthetic_pcm_wav_tone(duration_samples: usize, sample_rate: u32) -> Arc<[u8]> {
        let data_len = (duration_samples * 2) as u32;
        let mut bytes = Vec::with_capacity(44 + data_len as usize);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16_u32.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&sample_rate.to_le_bytes());
        bytes.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        bytes.extend_from_slice(&2_u16.to_le_bytes());
        bytes.extend_from_slice(&16_u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        for index in 0..duration_samples {
            let phase = index as f32 * 555.0 / sample_rate as f32;
            let sample = ((phase - phase.floor()) * 2.0 - 1.0) * 0.2;
            bytes.extend_from_slice(&((sample * i16::MAX as f32) as i16).to_le_bytes());
        }
        Arc::from(bytes.into_boxed_slice())
    }

    #[test]
    fn synthetic_pcm_fixture_decodes_without_external_media() {
        let bytes = synthetic_pcm_wav_tone(4410, 44_100);
        let byte_len = bytes.len() as u64;
        let source = Decoder::builder()
            .with_data(AudioData::memory(bytes))
            .with_byte_len(byte_len)
            .with_seekable(true)
            .build()
            .expect("synthetic PCM WAV fixture must decode locally");
        assert_eq!(source.channels().get(), 1);
        assert_eq!(source.sample_rate().get(), 44_100);
        assert!(source
            .total_duration()
            .is_some_and(|duration| (duration.as_secs_f32() - 0.1).abs() < 0.02));
    }

    #[test]
    fn audio_data_memory_is_seekable_and_cloneable() {
        let data = AudioData::memory(vec![1, 2, 3, 4].into());
        assert_eq!(data.byte_len(), Some(4));
        let mut clone = data.try_clone().unwrap();
        assert_eq!(clone.seek(SeekFrom::Start(2)).unwrap(), 2);
        let mut out = Vec::new();
        clone.read_to_end(&mut out).unwrap();
        assert_eq!(out, vec![3, 4]);
    }

    #[test]
    fn progressive_reader_uses_range_restart_for_far_seek() {
        use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};

        let bytes: Arc<Vec<u8>> = Arc::new((0..=255_u8).cycle().take(600_000).collect());
        let calls = Arc::new(AtomicUsize::new(0));
        let factory_bytes = Arc::clone(&bytes);
        let factory_calls = Arc::clone(&calls);
        let restart: Arc<RestartFactory> = Arc::new(move |offset| {
            factory_calls.fetch_add(1, AtomicOrdering::Relaxed);
            Ok(
                Box::new(Cursor::new(factory_bytes[offset as usize..].to_vec()))
                    as Box<dyn Read + Send>,
            )
        });
        let initial = Cursor::new(Vec::new());
        let mut reader =
            ProgressiveReader::with_restart(initial, Some(bytes.len() as u64), Some(restart));
        assert_eq!(reader.seek(SeekFrom::Start(400_000)).unwrap(), 400_000);
        let mut out = [0_u8; 4];
        reader.read_exact(&mut out).unwrap();
        assert_eq!(out, bytes[400_000..400_004]);
        assert!(calls.load(AtomicOrdering::Relaxed) >= 1);
    }

    #[test]
    fn progressive_range_failure_is_explicit_and_different_offset_can_recover() {
        use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};

        let bytes: Arc<Vec<u8>> = Arc::new((0..=255_u8).cycle().take(600_000).collect());
        let calls = Arc::new(AtomicUsize::new(0));
        let factory_bytes = Arc::clone(&bytes);
        let factory_calls = Arc::clone(&calls);
        let restart: Arc<RestartFactory> = Arc::new(move |offset| {
            let call = factory_calls.fetch_add(1, AtomicOrdering::Relaxed);
            if call == 0 {
                return Err(io::Error::other("synthetic delayed range failure"));
            }
            Ok(
                Box::new(Cursor::new(factory_bytes[offset as usize..].to_vec()))
                    as Box<dyn Read + Send>,
            )
        });
        let mut reader = ProgressiveReader::with_restart(
            Cursor::new(Vec::new()),
            Some(bytes.len() as u64),
            Some(restart),
        );
        reader.seek(SeekFrom::Start(400_000)).unwrap();
        let mut out = [0_u8; 4];
        let err = reader
            .read_exact(&mut out)
            .expect_err("failed range must surface instead of stalling");
        assert!(err.to_string().contains("Range seek failed"));
        let err = reader
            .read_exact(&mut out)
            .expect_err("repeating the same failed offset must not wait forever");
        assert!(err.to_string().contains("Range seek failed"));
        assert_eq!(calls.load(AtomicOrdering::Relaxed), 1);

        reader.seek(SeekFrom::Start(410_000)).unwrap();
        reader
            .read_exact(&mut out)
            .expect("a different offset may retry and recover");
        assert_eq!(out, bytes[410_000..410_004]);
        assert_eq!(calls.load(AtomicOrdering::Relaxed), 2);
    }

    struct AlwaysFailingReader;

    impl Read for AlwaysFailingReader {
        fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("synthetic source failure"))
        }
    }

    #[test]
    fn progressive_failed_restart_does_not_append_stale_source_bytes() {
        use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};

        let bytes: Arc<Vec<u8>> = Arc::new((0..=255_u8).cycle().take(600_000).collect());
        let calls = Arc::new(AtomicUsize::new(0));
        let factory_bytes = Arc::clone(&bytes);
        let factory_calls = Arc::clone(&calls);
        let restart: Arc<RestartFactory> = Arc::new(move |offset| {
            let call = factory_calls.fetch_add(1, AtomicOrdering::Relaxed);
            if call == 0 {
                return Err(io::Error::other("synthetic failed restart"));
            }
            Ok(
                Box::new(Cursor::new(factory_bytes[offset as usize..].to_vec()))
                    as Box<dyn Read + Send>,
            )
        });
        let (tx, rx) = channel();
        let mut reader = ProgressiveReader::with_restart(
            ChunkedReader {
                rx,
                current: Default::default(),
            },
            Some(bytes.len() as u64),
            Some(restart),
        );

        tx.send(vec![0xaa]).unwrap();
        wait_until(|| {
            !reader
                .state
                .inner
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .bytes
                .is_empty()
        });
        reader.seek(SeekFrom::Start(400_000)).unwrap();
        // Request the restart before waking the deliberately blocking source. This
        // mirrors the read-path ordering but removes a scheduler race: otherwise a
        // fast Windows worker can consume the wake-up byte for generation 0 and
        // block again before the test thread has requested generation 1.
        reader.request_restart(400_000);
        tx.send(vec![0xaa]).unwrap();
        let mut out = [0_u8; 4];
        let err = reader
            .read_exact(&mut out)
            .expect_err("failed restart must surface explicitly");
        assert!(err.to_string().contains("Range seek failed"));

        tx.send(vec![0xee; 16]).unwrap();
        thread::sleep(Duration::from_millis(80));
        {
            let inner = reader.state.inner.lock().unwrap_or_else(|e| e.into_inner());
            assert!(
                inner.bytes.is_empty(),
                "failed restart must discard stale bytes and park the old source"
            );
        }

        reader.seek(SeekFrom::Start(410_000)).unwrap();
        reader
            .read_exact(&mut out)
            .expect("a later valid restart generation must recover");
        assert_eq!(out, bytes[410_000..410_004]);
    }

    #[test]
    fn progressive_source_error_parks_worker_and_restart_can_recover() {
        let bytes: Arc<Vec<u8>> = Arc::new((0..=255_u8).cycle().take(600_000).collect());
        let factory_bytes = Arc::clone(&bytes);
        let restart: Arc<RestartFactory> = Arc::new(move |offset| {
            Ok(
                Box::new(Cursor::new(factory_bytes[offset as usize..].to_vec()))
                    as Box<dyn Read + Send>,
            )
        });
        let mut reader = ProgressiveReader::with_restart(
            AlwaysFailingReader,
            Some(bytes.len() as u64),
            Some(restart),
        );
        let mut out = [0_u8; 4];
        let err = reader
            .read_exact(&mut out)
            .expect_err("initial synthetic source failure must surface");
        assert!(err.to_string().contains("synthetic source failure"));

        reader.seek(SeekFrom::Start(400_000)).unwrap();
        reader
            .read_exact(&mut out)
            .expect("worker must remain parked rather than dead so a later restart can recover");
        assert_eq!(out, bytes[400_000..400_004]);
    }

    #[test]
    fn progressive_truncated_eof_is_explicit_terminal_error() {
        let mut reader = ProgressiveReader::new(Cursor::new(vec![1, 2, 3, 4, 5]), Some(10));
        let mut out = Vec::new();
        let err = reader
            .read_to_end(&mut out)
            .expect_err("truncated EOF must not look like a complete stream");
        assert!(err.to_string().contains("progressive stream truncated"));
        assert_eq!(out, vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn progressive_empty_range_eof_is_terminal_error_not_infinite_wait() {
        let restart: Arc<RestartFactory> =
            Arc::new(move |_offset| Ok(Box::new(Cursor::new(Vec::new())) as Box<dyn Read + Send>));
        let mut reader =
            ProgressiveReader::with_restart(Cursor::new(Vec::new()), Some(600_000), Some(restart));
        reader.seek(SeekFrom::Start(400_000)).unwrap();
        let mut out = [0_u8; 4];
        let err = reader
            .read_exact(&mut out)
            .expect_err("empty truncated range must fail explicitly instead of waiting forever");
        assert!(err.to_string().contains("progressive stream truncated"));
    }

    #[test]
    fn progressive_memory_limit_is_bounded_and_explicit() {
        let restart: Arc<RestartFactory> = Arc::new(|offset| {
            let mut data = vec![7_u8; 64];
            data[0] = offset as u8;
            Ok(Box::new(Cursor::new(data)) as Box<dyn Read + Send>)
        });
        let mut reader = ProgressiveReader::with_restart_memory_limit(
            Cursor::new(vec![7_u8; 64]),
            Some(64),
            Some(restart),
            16,
        );
        let mut out = Vec::new();
        let err = reader
            .read_to_end(&mut out)
            .expect_err("crossing the synthetic memory cap must be explicit");
        assert!(err.to_string().contains("progressive memory limit"));
        assert_eq!(out, vec![7_u8; 16]);
    }

    #[test]
    fn progressive_memory_limit_stops_worker_instead_of_draining_stream() {
        struct CountingReader {
            remaining: usize,
            reads: Arc<AtomicU64>,
        }
        impl Read for CountingReader {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                self.reads.fetch_add(1, Ordering::Relaxed);
                if self.remaining == 0 || buf.is_empty() {
                    return Ok(0);
                }
                self.remaining -= 1;
                buf[0] = 5;
                Ok(1)
            }
        }
        let restart: Arc<RestartFactory> =
            Arc::new(|_| Ok(Box::new(Cursor::new(vec![5_u8; 64])) as Box<dyn Read + Send>));
        let reads = Arc::new(AtomicU64::new(0));
        let mut reader = ProgressiveReader::with_restart_memory_limit(
            CountingReader {
                remaining: 64,
                reads: Arc::clone(&reads),
            },
            Some(64),
            Some(restart),
            16,
        );
        let mut out = Vec::new();
        let err = reader.read_to_end(&mut out).unwrap_err();
        assert!(err.to_string().contains("progressive memory limit"));
        thread::sleep(Duration::from_millis(50));
        assert!(
            reads.load(Ordering::Relaxed) <= 17,
            "worker kept draining after limit: {} reads",
            reads.load(Ordering::Relaxed)
        );
    }

    #[test]
    fn progressive_unknown_length_rejects_seek_from_end() {
        let mut reader = ProgressiveReader::new(Cursor::new(vec![1_u8, 2, 3]), None);
        assert!(reader.seek(SeekFrom::End(0)).is_err());
        assert_eq!(reader.seek(SeekFrom::Start(2)).unwrap(), 2);
    }

    #[test]
    fn buffered_pcm_source_preserves_samples_and_never_blocks_on_empty_producer() {
        let samples = vec![0.25_f32; 4096];
        let input = rodio::buffer::SamplesBuffer::new(
            NonZeroU16::new(1).unwrap(),
            NonZeroU32::new(44_100).unwrap(),
            samples.clone(),
        );
        let mut source = BufferedPcmSource::new(input);
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            let (lock, _) = &*source.state;
            let guard = lock.lock().unwrap();
            if guard.samples.len() >= samples.len() && guard.done {
                break;
            }
            drop(guard);
            thread::sleep(Duration::from_millis(2));
        }
        let mut output = Vec::new();
        while output.len() < samples.len() {
            output.push(source.next().unwrap());
        }
        assert_eq!(output.len(), samples.len());
        assert!(output.iter().all(|sample| (*sample - 0.25).abs() < 1e-6));
        // Exhausted or stalled producer returns None/silence immediately, never blocks.
        let started = Instant::now();
        let _ = source.next();
        assert!(started.elapsed() < Duration::from_millis(50));
    }

    #[test]
    fn buffered_pcm_source_bounds_capacity_and_applies_backpressure() {
        struct CountingSource {
            remaining: u64,
            produced: Arc<AtomicU64>,
        }
        impl Iterator for CountingSource {
            type Item = f32;
            fn next(&mut self) -> Option<f32> {
                if self.remaining == 0 {
                    return None;
                }
                self.remaining -= 1;
                self.produced.fetch_add(1, Ordering::SeqCst);
                Some(0.125)
            }
        }
        impl Source for CountingSource {
            fn current_span_len(&self) -> Option<usize> {
                None
            }
            fn channels(&self) -> ChannelCount {
                NonZeroU16::new(1).unwrap()
            }
            fn sample_rate(&self) -> SampleRate {
                NonZeroU32::new(44_100).unwrap()
            }
            fn total_duration(&self) -> Option<Duration> {
                None
            }
        }
        let produced = Arc::new(AtomicU64::new(0));
        let source = CountingSource {
            remaining: 10_000,
            produced: Arc::clone(&produced),
        };
        let mut buffered = BufferedPcmSource::new_with_capacity(source, 64);
        let deadline = Instant::now() + Duration::from_secs(2);
        while produced.load(Ordering::SeqCst) < 64 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(produced.load(Ordering::SeqCst), 64);
        thread::sleep(Duration::from_millis(40));
        assert_eq!(
            produced.load(Ordering::SeqCst),
            64,
            "producer must block at the bounded capacity"
        );
        {
            let (lock, _) = &*buffered.state;
            let guard = lock.lock().unwrap();
            assert!(guard.samples.len() <= 64);
            assert_eq!(guard.samples.len(), 64);
        }
        for _ in 0..10 {
            assert_eq!(buffered.next(), Some(0.125));
        }
        let deadline = Instant::now() + Duration::from_secs(2);
        while produced.load(Ordering::SeqCst) < 74 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(produced.load(Ordering::SeqCst), 74);
        {
            let (lock, _) = &*buffered.state;
            let guard = lock.lock().unwrap();
            assert!(guard.samples.len() <= 64);
        }
    }

    #[test]
    fn buffered_pcm_source_underruns_as_silence_and_recovers_when_producer_unstalls() {
        struct StalledSource {
            rx: Receiver<Option<f32>>,
        }
        impl Iterator for StalledSource {
            type Item = f32;
            fn next(&mut self) -> Option<f32> {
                match self.rx.recv() {
                    Ok(Some(sample)) => Some(sample),
                    _ => None,
                }
            }
        }
        impl Source for StalledSource {
            fn current_span_len(&self) -> Option<usize> {
                None
            }
            fn channels(&self) -> ChannelCount {
                NonZeroU16::new(1).unwrap()
            }
            fn sample_rate(&self) -> SampleRate {
                NonZeroU32::new(44_100).unwrap()
            }
            fn total_duration(&self) -> Option<Duration> {
                None
            }
        }
        let (tx, rx) = std::sync::mpsc::sync_channel(8);
        let mut buffered = BufferedPcmSource::new_with_capacity(StalledSource { rx }, 4);
        let started = Instant::now();
        assert_eq!(buffered.next(), Some(0.0));
        assert!(
            started.elapsed() < Duration::from_millis(50),
            "underrun must return silence immediately"
        );
        for _ in 0..4 {
            tx.send(Some(0.75)).unwrap();
        }
        drop(tx);
        let mut recovered = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(2);
        while recovered.len() < 4 && Instant::now() < deadline {
            match buffered.next() {
                Some(value) if value != 0.0 => recovered.push(value),
                _ => thread::sleep(Duration::from_millis(2)),
            }
        }
        assert_eq!(recovered, vec![0.75; 4]);
    }

    #[test]
    fn buffered_pcm_source_drop_stops_producer_and_releases_source() {
        struct DropFlagSource {
            dropped: Arc<AtomicBool>,
        }
        impl Iterator for DropFlagSource {
            type Item = f32;
            fn next(&mut self) -> Option<f32> {
                Some(0.5)
            }
        }
        impl Source for DropFlagSource {
            fn current_span_len(&self) -> Option<usize> {
                None
            }
            fn channels(&self) -> ChannelCount {
                NonZeroU16::new(1).unwrap()
            }
            fn sample_rate(&self) -> SampleRate {
                NonZeroU32::new(44_100).unwrap()
            }
            fn total_duration(&self) -> Option<Duration> {
                None
            }
        }
        impl Drop for DropFlagSource {
            fn drop(&mut self) {
                self.dropped.store(true, Ordering::SeqCst);
            }
        }
        let dropped = Arc::new(AtomicBool::new(false));
        let mut buffered = BufferedPcmSource::new_with_capacity(
            DropFlagSource {
                dropped: Arc::clone(&dropped),
            },
            16,
        );
        let deadline = Instant::now() + Duration::from_secs(2);
        while buffered.next() != Some(0.5) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(2));
        }
        drop(buffered);
        let deadline = Instant::now() + Duration::from_millis(800);
        while !dropped.load(Ordering::SeqCst) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        assert!(
            dropped.load(Ordering::SeqCst),
            "dropping the buffered source must stop the producer and drop the decoder"
        );
    }

    #[test]
    fn buffered_pcm_source_seek_returns_without_waiting_for_slow_decoder() {
        struct SlowSeekSource {
            inner: rodio::buffer::SamplesBuffer,
            seek_calls: Arc<AtomicU64>,
        }
        impl Iterator for SlowSeekSource {
            type Item = f32;
            fn next(&mut self) -> Option<f32> {
                self.inner.next()
            }
        }
        impl Source for SlowSeekSource {
            fn current_span_len(&self) -> Option<usize> {
                self.inner.current_span_len()
            }
            fn channels(&self) -> ChannelCount {
                self.inner.channels()
            }
            fn sample_rate(&self) -> SampleRate {
                self.inner.sample_rate()
            }
            fn total_duration(&self) -> Option<Duration> {
                self.inner.total_duration()
            }
            fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
                self.seek_calls.fetch_add(1, Ordering::SeqCst);
                thread::sleep(Duration::from_millis(200));
                self.inner.try_seek(pos)
            }
        }
        let seek_calls = Arc::new(AtomicU64::new(0));
        let inner = rodio::buffer::SamplesBuffer::new(
            NonZeroU16::new(1).unwrap(),
            NonZeroU32::new(44_100).unwrap(),
            vec![0.4_f32; 4096],
        );
        let mut buffered = BufferedPcmSource::new_with_capacity(
            SlowSeekSource {
                inner,
                seek_calls: Arc::clone(&seek_calls),
            },
            128,
        );
        let started = Instant::now();
        buffered.try_seek(Duration::from_millis(500)).unwrap();
        assert!(
            started.elapsed() < Duration::from_millis(60),
            "BufferedPcmSource::try_seek must only signal the producer"
        );
        let deadline = Instant::now() + Duration::from_secs(2);
        while seek_calls.load(Ordering::SeqCst) == 0 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(seek_calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn bounded_seek_times_out_when_audio_callback_never_acknowledges() {
        let (player, mut queue_rx) = Player::new();
        player.append(rodio::buffer::SamplesBuffer::new(
            NonZeroU16::new(1).unwrap(),
            NonZeroU32::new(44_100).unwrap(),
            vec![0.25_f32; 2048],
        ));
        let player = Arc::new(player);
        let coordinator = SeekCoordinator::new();
        let started = Instant::now();
        let result = try_seek_with_timeout(
            &player,
            Duration::from_millis(100),
            Duration::from_millis(80),
            None,
            None,
            &coordinator,
        );
        assert!(matches!(result, Err(SeekFailure::Timeout)));
        assert!(started.elapsed() < Duration::from_millis(500));
        assert_eq!(coordinator.in_flight(), 1);
        // The in-flight worker remains bounded/owned by its permit; spawning is
        // still capped, and a second seek cannot stack an unbounded leak.
        assert_eq!(coordinator.in_flight(), 1);
        // Revive the synthetic callback by draining the queued player source; the
        // stuck worker then observes acknowledgement and releases its permit.
        for _ in 0..4096 {
            if queue_rx.next().is_none() {
                break;
            }
        }
        let deadline = Instant::now() + Duration::from_secs(2);
        while coordinator.in_flight() != 0 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            coordinator.in_flight(),
            0,
            "seek permit must be released when the callback acknowledges"
        );
        // A static heartbeat simulates a dead callback: reject before spawning.
        let stalled = Arc::new(AtomicU64::new(7));
        let result = try_seek_with_timeout(
            &player,
            Duration::from_millis(100),
            Duration::from_millis(40),
            Some(&stalled),
            None,
            &coordinator,
        );
        assert!(matches!(result, Err(SeekFailure::CallbackStalled)));
        assert_eq!(coordinator.in_flight(), 0);
    }

    #[test]
    fn callback_heartbeat_reports_progress_from_audio_source_polling() {
        struct OneSample;
        impl Iterator for OneSample {
            type Item = f32;
            fn next(&mut self) -> Option<f32> {
                Some(0.0)
            }
        }
        impl Source for OneSample {
            fn current_span_len(&self) -> Option<usize> {
                None
            }
            fn channels(&self) -> ChannelCount {
                NonZeroU16::new(1).unwrap()
            }
            fn sample_rate(&self) -> SampleRate {
                NonZeroU32::new(44_100).unwrap()
            }
            fn total_duration(&self) -> Option<Duration> {
                None
            }
        }
        let mut source = BufferedPcmSource::new_with_capacity(OneSample, 4);
        let heartbeat = source.heartbeat();
        assert!(!callback_heartbeat_alive(
            &heartbeat,
            Duration::from_millis(30)
        ));
        let polled = Arc::clone(&heartbeat);
        thread::spawn(move || {
            for _ in 0..20 {
                let _ = polled.load(Ordering::Relaxed);
                thread::sleep(Duration::from_millis(5));
            }
        });
        // Pulling BufferedPcmSource::next simulates the audio callback consuming samples.
        let deadline = Instant::now() + Duration::from_secs(1);
        while heartbeat.load(Ordering::Relaxed) == 0 && Instant::now() < deadline {
            let _ = source.next();
            thread::sleep(Duration::from_millis(2));
        }
        assert!(heartbeat.load(Ordering::Relaxed) > 0);
    }
}
