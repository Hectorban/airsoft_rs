#![no_std]

// Core modular components that provide real value
pub mod lcd;
pub mod keypad;
pub mod neopixel;

// Note: Complex hardware initialization stays in main.rs
// This keeps the embedded system practical while still being modular
