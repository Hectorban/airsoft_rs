#![no_std]
#![no_main]

extern crate alloc;
use alloc::string::String;
use embassy_executor::Spawner;
use embassy_time::{Duration, Timer};
use esp_hal::{
    clock::CpuClock,
    i2c::master::{I2c, Config},
    ledc::{Ledc, LowSpeed, LSGlobalClkSource, channel, timer},
    rmt::Rmt,
    timer::timg::TimerGroup,
    time::Rate,
    Blocking,
};
use esp_hal_smartled::{smart_led_buffer, SmartLedsAdapter};
use esp_hal_buzzer::{song, Buzzer, ToneValue, notes::*};
use log::info;
use smart_leds::{brightness, SmartLedsWrite, RGB8};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

// This creates a default app-descriptor required by the esp-idf bootloader.
esp_bootloader_esp_idf::esp_app_desc!();

const NUM_LEDS: usize = 10;

// I2C addresses (common defaults - adjust if needed)
const LCD_ADDRESS: u8 = 0x27;  // or 0x3F
const KEYPAD_ADDRESS: u8 = 0x20;  // or 0x21-0x27

// LCD commands
const LCD_BACKLIGHT: u8 = 0x08;
const LCD_ENABLE: u8 = 0x04;
const LCD_CMD: u8 = 0x00;
const LCD_CHAR: u8 = 0x01;

// Keypad mapping for 4x4 matrix
const KEYPAD_KEYS: [[char; 4]; 4] = [
    ['d', '#', '0', '*'],
    ['c', '9', '8', '7'],
    ['b', '6', '5', '4'],
    ['a', '3', '2', '1'],
];

struct I2cLcd {
    address: u8,
}

impl I2cLcd {
    fn new(address: u8) -> Self {
        Self { address }
    }

    async fn init(&mut self, i2c: &mut I2c<'_, Blocking>) {
        Timer::after(Duration::from_millis(50)).await;
        
        // Initialize in 4-bit mode
        self.write_nibble(i2c, 0x03, false).await;
        Timer::after(Duration::from_millis(5)).await;
        self.write_nibble(i2c, 0x03, false).await;
        Timer::after(Duration::from_micros(150)).await;
        self.write_nibble(i2c, 0x03, false).await;
        self.write_nibble(i2c, 0x02, false).await;
        
        // Function set: 4-bit, 2 lines, 5x8 dots
        self.write_byte(i2c, 0x28, false).await;
        // Display on, cursor off, blink off
        self.write_byte(i2c, 0x0C, false).await;
        // Clear display
        self.write_byte(i2c, 0x01, false).await;
        Timer::after(Duration::from_millis(2)).await;
        // Entry mode set
        self.write_byte(i2c, 0x06, false).await;
    }

    async fn write_nibble(&mut self, i2c: &mut I2c<'_, Blocking>, nibble: u8, rs: bool) {
        let data = (nibble << 4) | LCD_BACKLIGHT | if rs { LCD_CHAR } else { LCD_CMD };
        let _ = i2c.write(self.address, &[data | LCD_ENABLE]);
        Timer::after(Duration::from_micros(1)).await;
        let _ = i2c.write(self.address, &[data & !LCD_ENABLE]);
        Timer::after(Duration::from_micros(50)).await;
    }

    async fn write_byte(&mut self, i2c: &mut I2c<'_, Blocking>, byte: u8, rs: bool) {
        self.write_nibble(i2c, byte >> 4, rs).await;
        self.write_nibble(i2c, byte & 0x0F, rs).await;
    }

    async fn clear(&mut self, i2c: &mut I2c<'_, Blocking>) {
        self.write_byte(i2c, 0x01, false).await;
        Timer::after(Duration::from_millis(2)).await;
    }

    async fn set_cursor(&mut self, i2c: &mut I2c<'_, Blocking>, col: u8, row: u8) {
        let row_offsets = [0x00, 0x40];
        self.write_byte(i2c, 0x80 | (col + row_offsets[row as usize]), false).await;
    }

    async fn print(&mut self, i2c: &mut I2c<'_, Blocking>, text: &str) {
        for ch in text.chars() {
            self.write_byte(i2c, ch as u8, true).await;
        }
    }
}

struct I2cKeypad {
    address: u8,
}

impl I2cKeypad {
    fn new(address: u8) -> Self {
        Self { address }
    }

    async fn scan(&mut self, i2c: &mut I2c<'_, Blocking>) -> Option<char> {
        for col in 0..4 {
            // Set column low, others high
            let col_mask = !(1 << (col + 4));
            let _ = i2c.write(self.address, &[col_mask]);
            Timer::after(Duration::from_micros(10)).await;
            
            // Read rows
            let mut buf = [0u8];
            if i2c.read(self.address, &mut buf).is_ok() {
                let rows = buf[0] & 0x0F;
                
                for row in 0..4 {
                    if rows & (1 << row) == 0 {
                        // Reset all columns high
                        let _ = i2c.write(self.address, &[0xF0]);
                        return Some(KEYPAD_KEYS[row][col]);
                    }
                }
            }
        }
        
        // Reset all columns high
        let _ = i2c.write(self.address, &[0xF0]);
        None
    }
}

#[esp_hal_embassy::main]
async fn main(_spawner: Spawner) {
    esp_println::logger::init_logger_from_env();
    
    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);
    esp_alloc::heap_allocator!(size: 64 * 1024);
    
    let timer0 = TimerGroup::new(peripherals.TIMG1);
    esp_hal_embassy::init(timer0.timer0);
    
    info!("LCD + Keypad + NeoPixel + Buzzer Demo starting!");
    
    // Initialize I2C
    let mut i2c = I2c::new(
        peripherals.I2C0,
        Config::default(),
    ).unwrap()
     .with_sda(peripherals.GPIO21)
     .with_scl(peripherals.GPIO22);
    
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
    
    let mut led_strip1 = SmartLedsAdapter::new(rmt.channel0, peripherals.GPIO32, buffer1);
    let mut led_strip2 = SmartLedsAdapter::new(rmt.channel1, peripherals.GPIO33, buffer2);
    
    // Initialize Buzzer using esp-hal-buzzer
    let mut ledc = Ledc::new(peripherals.LEDC);
    ledc.set_global_slow_clock(LSGlobalClkSource::APBClk);
    
    let mut buzzer = Buzzer::new(
        &ledc,
        timer::Number::Timer0,
        channel::Number::Channel0,
        peripherals.GPIO25,
    );

    // LED colors buffer
    let colors_off: [RGB8; NUM_LEDS] = [RGB8::new(0, 0, 0); NUM_LEDS];
    let colors_white: [RGB8; NUM_LEDS] = [RGB8::new(255, 255, 255); NUM_LEDS];
    
    // Turn off LEDs initially
    let _ = led_strip1.write(brightness(colors_off.iter().cloned(), 32));
    let _ = led_strip2.write(brightness(colors_off.iter().cloned(), 32));
    
    let mut display_buffer = String::new();
    let mut last_key: Option<char> = None;
    
    info!("Starting main loop...");
    
    loop {
        // Scan keypad
        if let Some(key) = keypad.scan(&mut i2c).await {
            if last_key != Some(key) {
                info!("Key pressed: {}", key);
                
                // Flash LEDs white and play buzzer tone
                let _ = led_strip1.write(brightness(colors_white.iter().cloned(), 32));
                let _ = led_strip2.write(brightness(colors_white.iter().cloned(), 32));
                
                // Play different tones based on the key pressed
                let frequency = match key {
                    '1' | '2' | '3' => 262, // C4
                    '4' | '5' | '6' => 330, // E4
                    '7' | '8' | '9' => 392, // G4
                    '0' => 523,             // C5
                    'a' | 'b' | 'c' | 'd' => 440, // A4
                    '*' => 660,             // E5
                    '#' => 784,             // G5
                    _ => 294,               // D4
                };
                
                // Play the frequency on the buzzer
                buzzer.play(frequency).unwrap();
                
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
                
                // Turn LEDs and buzzer off
                let _ = led_strip1.write(brightness(colors_off.iter().cloned(), 32));
                let _ = led_strip2.write(brightness(colors_off.iter().cloned(), 32));
                buzzer.mute().unwrap(); // Turn off buzzer
                
                last_key = Some(key);
            }
        } else {
            last_key = None;
        }
        
        Timer::after(Duration::from_millis(50)).await;
    }
}
