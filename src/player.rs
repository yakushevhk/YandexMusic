//! Фоновый аудиоплеер на базе `rodio` с ленивой инициализацией аудиоустройства.

use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player};
use std::io::Cursor;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

#[derive(Debug)]
pub enum PlayerCommand {
    Load { bytes: Arc<[u8]>, generation: u64 },
    Pause,
    Resume,
    Stop,
    Seek(f64),
    Volume(f32),
    Shutdown,
}

#[derive(Clone, Debug)]
pub enum PlayerEvent {
    Position {
        generation: u64,
        position: f64,
        paused: bool,
        empty: bool,
    },
    Ended {
        generation: u64,
    },
    Error(String),
}

pub struct PlayerHandle {
    tx: Sender<PlayerCommand>,
    rx: Receiver<PlayerEvent>,
}

impl PlayerHandle {
    pub fn new() -> Self {
        let (tx, cmd_rx) = channel::<PlayerCommand>();
        let (evt_tx, rx) = channel::<PlayerEvent>();
        thread::spawn(move || player_thread(cmd_rx, evt_tx));
        Self { tx, rx }
    }

    pub fn load(&self, bytes: Arc<[u8]>, generation: u64) {
        let _ = self.tx.send(PlayerCommand::Load { bytes, generation });
    }
    pub fn pause(&self) {
        let _ = self.tx.send(PlayerCommand::Pause);
    }
    pub fn resume(&self) {
        let _ = self.tx.send(PlayerCommand::Resume);
    }
    pub fn stop(&self) {
        let _ = self.tx.send(PlayerCommand::Stop);
    }
    pub fn seek(&self, pos: f64) {
        let _ = self.tx.send(PlayerCommand::Seek(pos));
    }
    pub fn volume(&self, volume: f32) {
        let _ = self.tx.send(PlayerCommand::Volume(volume));
    }
    pub fn drain_events(&self) -> Vec<PlayerEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            out.push(ev);
        }
        out
    }
}

fn open_music_sink() -> Result<MixerDeviceSink, rodio::DeviceSinkError> {
    DeviceSinkBuilder::from_default_device()
        .and_then(|builder| {
            builder
                .with_buffer_size(rodio::cpal::BufferSize::Fixed(4096))
                .open_sink_or_fallback()
        })
        .or_else(|_| DeviceSinkBuilder::open_default_sink())
}

fn open_sink(events: &Sender<PlayerEvent>) -> Option<MixerDeviceSink> {
    match open_music_sink() {
        Ok(mut sink) => {
            sink.log_on_drop(false);
            Some(sink)
        }
        Err(err) => {
            let _ = events.send(PlayerEvent::Error(format!(
                "Аудио-устройство недоступно: {}",
                err
            )));
            None
        }
    }
}

fn player_thread(rx: Receiver<PlayerCommand>, events: Sender<PlayerEvent>) {
    let mut sink: Option<MixerDeviceSink> = None;
    let mut player: Option<Player> = None;
    let mut generation = 0_u64;
    let mut was_empty = true;
    let mut volume = 0.82_f32;

    loop {
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                PlayerCommand::Load {
                    bytes,
                    generation: gen,
                } => {
                    generation = gen;
                    if sink.is_none() {
                        sink = open_sink(&events);
                    }
                    let Some(sink) = sink.as_ref() else {
                        continue;
                    };

                    let next_player = Player::connect_new(sink.mixer());
                    next_player.set_volume(volume);
                    let byte_len = bytes.len() as u64;
                    match Decoder::builder()
                        .with_data(Cursor::new(bytes))
                        .with_byte_len(byte_len)
                        .with_seekable(true)
                        .build()
                    {
                        Ok(source) => {
                            next_player.append(source);
                            next_player.play();
                            was_empty = false;
                            player = Some(next_player);
                        }
                        Err(err) => {
                            player = None;
                            let _ = events.send(PlayerEvent::Error(format!(
                                "Не удалось декодировать аудио: {}",
                                err
                            )));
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
                    if let Some(player) = player.take() {
                        player.stop();
                    }
                }
                PlayerCommand::Seek(pos) => {
                    if let Some(player) = player.as_ref() {
                        if let Err(err) = player.try_seek(Duration::from_secs_f64(pos.max(0.0))) {
                            let _ = events.send(PlayerEvent::Error(format!(
                                "Seek не поддержан потоком: {}",
                                err
                            )));
                        }
                    }
                }
                PlayerCommand::Volume(v) => {
                    volume = v.clamp(0.0, 1.0);
                    if let Some(player) = player.as_ref() {
                        player.set_volume(volume);
                    }
                }
                PlayerCommand::Shutdown => return,
            }
        }

        let (empty, paused, position) = if let Some(player) = player.as_ref() {
            (
                player.empty(),
                player.is_paused(),
                player.get_pos().as_secs_f64(),
            )
        } else {
            (true, true, 0.0)
        };
        let _ = events.send(PlayerEvent::Position {
            generation,
            position,
            paused,
            empty,
        });
        if !was_empty && empty {
            let _ = events.send(PlayerEvent::Ended { generation });
        }
        was_empty = empty;
        thread::sleep(Duration::from_millis(120));
    }
}

impl Drop for PlayerHandle {
    fn drop(&mut self) {
        let _ = self.tx.send(PlayerCommand::Shutdown);
    }
}
