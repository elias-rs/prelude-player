//! O que o sistema pede sobre movimento: "reduzir animações" e economia de bateria.

#[derive(Clone, Copy, Default, PartialEq)]
pub struct Motion {
    /// A pessoa desligou as animações do sistema.
    pub reduced: bool,
    /// Economia de bateria ligada.
    pub saver: bool,
}

#[cfg(windows)]
#[allow(unsafe_code)]
pub fn read() -> Motion {
    use std::ffi::c_void;

    const SPI_GETCLIENTAREAANIMATION: u32 = 0x1042;

    #[repr(C)]
    #[derive(Default)]
    struct PowerStatus {
        ac_line: u8,
        battery_flag: u8,
        battery_percent: u8,
        /// 1 = economia de bateria ligada
        system_flag: u8,
        life_time: u32,
        full_life_time: u32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, out: *mut c_void, flags: u32) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemPowerStatus(out: *mut PowerStatus) -> i32;
    }

    let mut animations = 1i32;
    let mut power = PowerStatus::default();
    // SAFETY: os dois ponteiros são de variáveis locais vivas, com o tamanho que
    // cada função do Windows escreve (um BOOL e um SYSTEM_POWER_STATUS).
    let (asked, powered) = unsafe {
        (
            SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut animations).cast(), 0),
            GetSystemPowerStatus(&raw mut power),
        )
    };
    Motion { reduced: asked != 0 && animations == 0, saver: powered != 0 && power.system_flag == 1 }
}

/// No Linux cada ambiente guarda isso num lugar; por enquanto, sem restrição.
#[cfg(not(windows))]
pub fn read() -> Motion {
    Motion::default()
}
