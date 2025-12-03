#[cfg(unix)] mod unix;
#[cfg(unix)] pub use unix::load_system_fonts;

#[cfg(windows)] mod windows;

#[cfg(windows)]
pub use windows::load_system_fonts;
