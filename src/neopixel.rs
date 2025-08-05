use esp_hal_smartled::SmartLedsAdapter;
use smart_leds::{brightness, SmartLedsWrite, RGB8};

pub trait SmartLedsAdapterExt {
    fn off(&mut self, num_leds: usize) -> Result<(), <Self as SmartLedsWrite>::Error>
    where
        Self: SmartLedsWrite;
    
    fn set_color(&mut self, num_leds: usize, color: RGB8) -> Result<(), <Self as SmartLedsWrite>::Error>
    where
        Self: SmartLedsWrite;
}

impl<T> SmartLedsAdapterExt for SmartLedsAdapter<T>
where
    SmartLedsAdapter<T>: SmartLedsWrite,
{
    fn off(&mut self, num_leds: usize) -> Result<(), <Self as SmartLedsWrite>::Error> {
        let colors_off: alloc::vec::Vec<RGB8> = alloc::vec![RGB8::new(0, 0, 0); num_leds];
        self.write(brightness(colors_off.iter().cloned(), 32))
    }
    
    fn set_color(&mut self, num_leds: usize, color: RGB8) -> Result<(), <Self as SmartLedsWrite>::Error> {
        let colors: alloc::vec::Vec<RGB8> = alloc::vec![color; num_leds];
        self.write(brightness(colors.iter().cloned(), 32))
    }
}
