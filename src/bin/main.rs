#![no_std]
#![no_main]

extern crate alloc;
use airsoft_gamemaster::neopixel::NeoPixelStrip;
use alloc::string::String;
use embassy_executor::Spawner;
use embassy_time::{Duration, Timer};
use esp_hal::{
    clock::CpuClock,
    i2c::master::{I2c, Config},
    rmt::Rmt,
    timer::timg::TimerGroup,
    time::Rate,
    Async,
};
use esp_hal_smartled::{smart_led_buffer, SmartLedsAdapter};
use log::info;
use smart_leds::{SmartLedsWrite, RGB8};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

esp_bootloader_esp_idf::esp_app_desc!();

const NUM_LEDS: usize = 10;

const LCD_ADDRESS: u8 = 0x27;  // or 0x3F
const KEYPAD_ADDRESS: u8 = 0x20;  // or 0x21-0x27

#[esp_hal_embassy::main]
async fn main(_spawner: Spawner) {
    // ESP32 init
    esp_println::logger::init_logger_from_env();

    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);
    esp_alloc::heap_allocator!(size: 64 * 1024);

    let timer0 = TimerGroup::new(peripherals.TIMG1);
    esp_hal_embassy::init(timer0.timer0);

    info!("LCD + Keypad + NeoPixel Demo starting!");

    // Initialize I2C
    let mut i2c = I2c::new(
        peripherals.I2C0,
        Config::default(),
    ).unwrap()
     .with_sda(peripherals.GPIO21)
     .with_scl(peripherals.GPIO22)
     .into_async();

    // Initialize LCD
    let mut lcd = I2cLcd::new(LCD_ADDRESS);
    lcd.init(&mut i2c).await;
    lcd.clear(&mut i2c).await;
    lcd.print(&mut i2c, "Ready!").await;

    // Initialize Keypad
    let mut keypad = I2cKeypad::new(KEYPAD_ADDRESS);

    // Initialize NeoPixels
    let rmt = Rmt::new(peripherals.RMT, Rate::from_mhz(80)).unwrap();
    let buffer1 = smart_led_buffer!(NUM_LEDS);
    let buffer2 = smart_led_buffer!(NUM_LEDS);

    let mut led_strip1 = NeoPixelStrip::new(
        SmartLedsAdapter::new(rmt.channel0, peripherals.GPIO32, buffer1),
        NUM_LEDS,
    );
    let mut led_strip2 = NeoPixelStrip::new(
        SmartLedsAdapter::new(rmt.channel1, peripherals.GPIO33, buffer2),
        NUM_LEDS,
    );

    // Turn off LEDs initially
    let _ = led_strip1.off();
    let _ = led_strip2.off();

    let mut display_buffer = String::new();
    let mut last_key: Option<char> = None;

    info!("Starting main loop...");

    loop {
        // Scan keypad
        if let Some(key) = keypad.scan(&mut i2c).await {
            if last_key != Some(key) {
                info!("Key pressed: {}", key);

                // Flash LEDs white
                let _ = led_strip1.set_color(RGB8::new(255, 255, 255));
                let _ = led_strip2.set_color(RGB8::new(255, 255, 255));

                // Update LCD
                if display_buffer.len() >= 16 {
                    display_buffer.clear();
                    lcd.clear(&mut i2c).await;
                }

                display_buffer.push(key);
                lcd.set_cursor(&mut i2c, 0, 0).await;
                lcd.print(&mut i2c, "Key pressed:").await;
                lcd.set_cursor(&mut i2c, 0, 1).await;
                lcd.print(&mut i2c, display_buffer.as_str()).await;

                // Keep LEDs on for 100ms
                Timer::after(Duration::from_millis(100)).await;

                // Turn LEDs off
                let _ = led_strip1.off();
                let _ = led_strip2.off();

                last_key = Some(key);
            }
        } else {
            last_key = None;
        }

        Timer::after(Duration::from_millis(50)).await;
    }
}
