#![no_std]
#![no_main]
#![deny(clippy::unwrap_used)]

use core::cell::RefCell;

use cortex_m::interrupt::Mutex;
use embassy_executor::Spawner;
use embassy_futures::join::join;
use embassy_nrf::gpio::{Level, Output, OutputDrive};
use embassy_nrf::peripherals::USBD;
use embassy_nrf::usb::{Driver, HardwareVbusDetect, InterruptHandler};
use embassy_nrf::{bind_interrupts, usb};
use embassy_time::{Instant, Timer};
use embassy_usb::class::cdc_acm::{CdcAcmClass, State};
use embassy_usb::{Builder, Config};
use heapless::{String, Vec};
use nodbook_core::config::{BLINK_INTERVAL_MS, FRAME_LINE_LEN, MAX_BODY_LEN};
use nodbook_core::repo::InMemoryNoteRepository;
use nodbook_core::{
    parse_serial_line, BleTransport, Clock, DisplaySink, InputSource, KeyEvent, Logger,
    NodbookApp, NodbookError, PageFramebuffer128x64, SerialCommand,
};
use panic_halt as _;
use static_cell::StaticCell;

bind_interrupts!(struct Irqs {
    USBD => InterruptHandler<USBD>;
    POWER_CLOCK => usb::vbus_detect::InterruptHandler;
});

static TX_FRAMES: Mutex<RefCell<Option<[u8; FRAME_LINE_LEN]>>> = Mutex::new(None);
static RX_KEYS: Mutex<RefCell<Vec<KeyEvent, 16>>> = Mutex::new(Vec::new());
static RX_BLE: Mutex<RefCell<Vec<String<MAX_BODY_LEN>, 8>>> = Mutex::new(Vec::new());

struct UsbDisplay {
    fb: PageFramebuffer128x64,
}

impl UsbDisplay {
    const fn new() -> Self {
        Self {
            fb: PageFramebuffer128x64::new(),
        }
    }
}

impl DisplaySink for UsbDisplay {
    fn begin(&mut self) -> Result<(), NodbookError> {
        self.fb.begin()
    }
    fn clear(&mut self) {
        self.fb.clear();
    }
    fn draw_header(&mut self, text: &str) {
        self.fb.draw_header(text);
    }
    fn draw_line(&mut self, row: usize, text: &str, selected: bool) {
        self.fb.draw_line(row, text, selected);
    }
    fn flush(&mut self, force_stream: bool) -> Result<(), NodbookError> {
        #[cfg(feature = "sim-stream")]
        if force_stream {
            let mut line = [0u8; FRAME_LINE_LEN];
            self.fb.write_hex_frame(&mut line);
            cortex_m::interrupt::free(|cs| {
                *TX_FRAMES.borrow(cs).borrow_mut() = Some(line);
            });
        }
        #[cfg(not(feature = "sim-stream"))]
        let _ = force_stream;
        Ok(())
    }
    fn cols(&self) -> usize {
        self.fb.cols()
    }
    fn visible_rows(&self) -> usize {
        self.fb.visible_rows()
    }
}

struct SerialBleBridge;

impl BleTransport for SerialBleBridge {
    fn begin(&mut self, _device_name: &str) -> Result<(), NodbookError> {
        Ok(())
    }
    fn poll_rx<'a>(&mut self, buf: &'a mut [u8]) -> Option<&'a str> {
        let msg = cortex_m::interrupt::free(|cs| {
            let mut q = RX_BLE.borrow(cs).borrow_mut();
            if q.is_empty() {
                None
            } else {
                Some(q.remove(0))
            }
        })?;
        let bytes = msg.as_bytes();
        let n = bytes.len().min(buf.len());
        buf[..n].copy_from_slice(&bytes[..n]);
        core::str::from_utf8(&buf[..n]).ok()
    }
    fn send_line(&mut self, _line: &str) -> Result<(), NodbookError> {
        Ok(())
    }
    fn is_connected(&self) -> bool {
        false
    }
}

struct QueueInput;

impl InputSource for QueueInput {
    fn poll_key(&mut self) -> Option<KeyEvent> {
        cortex_m::interrupt::free(|cs| {
            let mut q = RX_KEYS.borrow(cs).borrow_mut();
            if q.is_empty() {
                None
            } else {
                Some(q.remove(0))
            }
        })
    }
}

struct EmbassyClock;

impl Clock for EmbassyClock {
    fn millis(&self) -> u32 {
        Instant::now().as_millis() as u32
    }
}

struct NullLogger;

impl Logger for NullLogger {
    fn info(&mut self, _msg: &str) {}
}

#[embassy_executor::task]
async fn blink_task(mut led: Output<'static>) {
    loop {
        led.toggle();
        Timer::after_millis(u64::from(BLINK_INTERVAL_MS)).await;
    }
}

async fn write_usb_chunks(
    class: &mut CdcAcmClass<'static, Driver<'static, USBD, HardwareVbusDetect>>,
    data: &[u8],
) {
    for chunk in data.chunks(64) {
        if class.write_packet(chunk).await.is_err() {
            break;
        }
    }
}

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let p = embassy_nrf::init(Default::default());

    // Pro Micro nRF52840 onboard LED is commonly P0.15
    let led = Output::new(p.P0_15, Level::Low, OutputDrive::Standard);
    let _ = spawner.spawn(blink_task(led));

    let driver = Driver::new(p.USBD, Irqs, HardwareVbusDetect::new(Irqs));

    let mut config = Config::new(0x239A, 0x8029);
    config.manufacturer = Some("Nodbook");
    config.product = Some("Nodbook nRF52840");
    config.serial_number = Some("NODBOOK-01");
    config.max_power = 100;
    config.max_packet_size_0 = 64;

    static CONFIG_DESC: StaticCell<[u8; 256]> = StaticCell::new();
    static BOS_DESC: StaticCell<[u8; 256]> = StaticCell::new();
    static CONTROL_BUF: StaticCell<[u8; 64]> = StaticCell::new();
    static CDC_STATE: StaticCell<State> = StaticCell::new();

    let mut builder = Builder::new(
        driver,
        config,
        CONFIG_DESC.init([0; 256]),
        BOS_DESC.init([0; 256]),
        &mut [],
        CONTROL_BUF.init([0; 64]),
    );

    let mut cdc = CdcAcmClass::new(&mut builder, CDC_STATE.init(State::new()), 64);
    let mut usb = builder.build();

    let mut app = NodbookApp::new(
        UsbDisplay::new(),
        InMemoryNoteRepository::new(),
        SerialBleBridge,
        QueueInput,
        EmbassyClock,
        NullLogger,
    );
    app.begin("Nodbook", true);

    let usb_fut = usb.run();
    let app_fut = async {
        let mut rx_line = String::<MAX_BODY_LEN>::new();
        let mut pkt = [0u8; 64];
        loop {
            cdc.wait_connection().await;
            loop {
                // Non-blocking app tick + pending frame stream
                app.tick();
                let maybe_frame = cortex_m::interrupt::free(|cs| TX_FRAMES.borrow(cs).borrow_mut().take());
                if let Some(frame) = maybe_frame {
                    write_usb_chunks(&mut cdc, &frame).await;
                }

                // Poll incoming USB packets with a short timeout via select/timer
                match embassy_futures::select::select(
                    cdc.read_packet(&mut pkt),
                    Timer::after_millis(10),
                )
                .await
                {
                    embassy_futures::select::Either::First(Ok(n)) => {
                        for &b in &pkt[..n] {
                            if b == b'\n' {
                                if let Some(cmd) = parse_serial_line(rx_line.as_str()) {
                                    cortex_m::interrupt::free(|cs| match cmd {
                                        SerialCommand::Key(k) => {
                                            let _ = RX_KEYS.borrow(cs).borrow_mut().push(k);
                                        }
                                        SerialCommand::SimBle(msg) => {
                                            let _ = RX_BLE.borrow(cs).borrow_mut().push(msg);
                                        }
                                    });
                                }
                                rx_line.clear();
                            } else if b != b'\r' {
                                let _ = rx_line.push(b as char);
                            }
                        }
                    }
                    embassy_futures::select::Either::First(Err(_)) => break,
                    embassy_futures::select::Either::Second(()) => {}
                }
            }
        }
    };

    join(usb_fut, app_fut).await;
}
