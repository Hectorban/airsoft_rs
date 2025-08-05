use esp_hal::rmt::TxChannel;
use esp_hal_smartled::{LedAdapterError, SmartLedsAdapter};
use smart_leds::{brightness, SmartLedsWrite, RGB8};

const BRIGHTNESS: u8 = 32;

pub struct NeoPixelStrip<'a, TX, const N: usize>
where
    TX: TxChannel,
{
    adapter: SmartLedsAdapter<'a, TX, N>,
    num_leds: usize,
}

impl<'a, TX, const N: usize> NeoPixelStrip<'a, TX, N>
where
    TX: TxChannel,
{
    pub fn new(adapter: SmartLedsAdapter<'a, TX, N>, num_leds: usize) -> Self {
        Self { adapter, num_leds }
    }

    pub fn set_color(&mut self, color: RGB8) -> Result<(), LedAdapterError> {
        let colors = core::iter::repeat(color).take(self.num_leds);
        self.adapter.write(brightness(colors, BRIGHTNESS))
    }

    pub fn off(&mut self) -> Result<(), LedAdapterError> {
        let black = RGB8::new(0, 0, 0);
        let colors = core::iter::repeat(black).take(self.num_leds);
        self.adapter.write(brightness(colors, BRIGHTNESS))
    }
}
