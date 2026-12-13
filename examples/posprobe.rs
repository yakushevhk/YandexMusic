use rodio::stream::DeviceSinkBuilder;
use rodio::{Decoder, Player};
use std::io::Cursor;
use std::time::{Duration, Instant};

fn main() {
    let path = std::env::args().nth(1).unwrap();
    let bytes = std::fs::read(path).unwrap();
    let stream = DeviceSinkBuilder::open_default_sink().unwrap();
    let player = Player::connect_new(stream.mixer());
    let len = bytes.len() as u64;
    let source = Decoder::builder()
        .with_data(Cursor::new(bytes))
        .with_byte_len(len)
        .with_seekable(true)
        .build()
        .unwrap();
    player.append(source);
    player.play();
    let start = Instant::now();
    for _ in 0..10 {
        std::thread::sleep(Duration::from_millis(500));
        println!(
            "wall {:.2} pos {:.2} empty {}",
            start.elapsed().as_secs_f64(),
            player.get_pos().as_secs_f64(),
            player.empty()
        );
    }
}
