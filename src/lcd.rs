use embassy_time::{Duration, Timer};
use esp_hal::{i2c::master::I2c, Blocking};

const LCD_BACKLIGHT: u8 = 0x08;
const LCD_ENABLE: u8 = 0x04;
const LCD_CMD: u8 = 0x00;
const LCD_CHAR: u8 = 0x01;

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
