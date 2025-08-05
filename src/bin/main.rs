#![no_std]
#![no_main]

extern crate alloc;
use airsoft_gamemaster::{keypad::I2cKeypad, lcd::I2cLcd, neopixel::NeoPixelStrip};
use alloc::string::String;
use embassy_executor::Spawner;
use embassy_sync::{blocking_mutex::raw::NoopRawMutex, mutex::Mutex};
use embassy_time::{Duration, Timer};
use esp_hal::{
    clock::CpuClock,
    i2c::master::{I2c, Config},
    rmt::Rmt,
    timer::timg::TimerGroup,
    time::Rate,
    Async,
};
use esp_hal_smartled::{smart_led_buffer, SmartLedsAdapter, buffer_size};
use log::info;
use smart_leds::RGB8;
use static_cell::StaticCell;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

esp_bootloader_esp_idf::esp_app_desc!();

const NUM_LEDS: usize = 10;
const BUFFER_SIZE: usize = buffer_size(NUM_LEDS);

type I2cType = I2c<'static, Async>;

static I2C_BUS: StaticCell<Mutex<NoopRawMutex, I2cType>> = StaticCell::new();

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
    let i2c = I2c::new(
        peripherals.I2C0,
        Config::default(),
    ).unwrap()
     .with_sda(peripherals.GPIO21)
     .with_scl(peripherals.GPIO22)
     .into_async();
    
    let i2c_bus = I2C_BUS.init(Mutex::new(i2c));

    // Initialize LCD
    let mut lcd = I2cLcd::new(LCD_ADDRESS, i2c_bus);
    lcd.init().await;
    lcd.clear().await;
    lcd.print("Ready!").await;

    // Initialize Keypad
    let mut keypad = I2cKeypad::new(KEYPAD_ADDRESS, i2c_bus);

    // Initialize NeoPixels
    let rmt = Rmt::new(peripherals.RMT, Rate::from_mhz(80)).unwrap();
    let buffer1 = smart_led_buffer!(10);
    let buffer2 = smart_led_buffer!(10);

    let mut led_strip1 = NeoPixelStrip::<0, BUFFER_SIZE>::new(
        SmartLedsAdapter::new(rmt.channel0, peripherals.GPIO32, buffer1),
        NUM_LEDS,
    );
    let mut led_strip2 = NeoPixelStrip::<1, BUFFER_SIZE>::new(
        SmartLedsAdapter::new(rmt.channel1, peripherals.GPIO33, buffer2),
        NUM_LEDS,
    );

    // Turn off LEDs initially
    let _ = led_strip1.off_all();
    let _ = led_strip2.off_all();

    let mut display_buffer = String::new();
    let mut last_key: Option<char> = None;

    info!("Starting main loop...");

    loop {
        // Scan keypad
        if let Some(key) = keypad.scan().await {
            if last_key != Some(key) {
                info!("Key pressed: {}", key);

                // Flash LEDs white
                let _ = led_strip1.set_all_color(RGB8::new(255, 255, 255));
                let _ = led_strip2.set_all_color(RGB8::new(255, 255, 255));

                // Update LCD
                if display_buffer.len() >= 16 {
                    display_buffer.clear();
                    lcd.clear().await;
                }

                display_buffer.push(key);
                lcd.set_cursor(0, 0).await;
                lcd.print("Key pressed:").await;
                lcd.set_cursor(0, 1).await;
                lcd.print(display_buffer.as_str()).await;

                // Keep LEDs on for 100ms
                Timer::after(Duration::from_millis(100)).await;

                // Turn LEDs off
                let _ = led_strip1.off_all();
                let _ = led_strip2.off_all();

                last_key = Some(key);
            }
        } else {
            last_key = None;
        }

        Timer::after(Duration::from_millis(50)).await;
    }
}
