use embassy_time::{Duration, Timer};
use esp_hal::{i2c::master::I2c, Async};


pub struct I2cKeypad {
    address: u8,
}

impl I2cKeypad {
    const KEYPAD_KEYS: [[char; 4]; 4] = [
        ['d', '#', '0', '*'],
        ['c', '9', '8', '7'],
        ['b', '6', '5', '4'],
        ['a', '3', '2', '1'],
    ];

    fn new(address: u8) -> Self {
        Self { address }
    }

    async fn scan(&mut self, i2c: &mut I2c<'_, Async>) -> Option<char> {
        for col in 0..4 {
            // Set column low, others high
            let col_mask = !(1 << (col + 4));
            let _ = i2c.write(self.address, &[col_mask]).await;
            Timer::after(Duration::from_micros(10)).await;

            // Read rows
            let mut buf = [0u8];
            if i2c.read(self.address, &mut buf).await.is_ok() {
                let rows = buf[0] & 0x0F;

                for row in 0..4 {
                    if rows & (1 << row) == 0 {
                        // Reset all columns high
                        let _ = i2c.write(self.address, &[0xF0]).await;
                        return Some(Self::KEYPAD_KEYS[row][col]);
                    }
                }
            }
        }

        // Reset all columns high
        let _ = i2c.write(self.address, &[0xF0]).await;
        None
    }
}
