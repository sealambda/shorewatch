//! Button, battery and buzzer tasks (spec 7.5, 10.1).

use embassy_futures::select::select;
use embassy_nrf::gpio::Input;
use embassy_nrf::pwm::{DutyCycle, SimplePwm};
use embassy_nrf::saadc::Saadc;
use embassy_time::{Instant, Timer};
use fw_board::battery::{self, Smoother};
use fw_board::button::{ButtonClassifier, ButtonTiming, WakeGate};
use fw_board::buzzer;

use crate::shared::{self, AppEvent, BUZZ};

/// SOS button, active low with the internal pull-up (ADR 0032). After a
/// wake from soft off by the button, the press that woke the tag is kept from
/// the classifier until it is released (ADR 0057).
#[embassy_executor::task]
pub async fn button_task(mut pin: Input<'static>, woke_by_button: bool) -> ! {
    let mut gate = WakeGate::new(woke_by_button);
    while !gate.pass(pin.is_low()) {
        pin.wait_for_high().await;
    }
    let mut c = ButtonClassifier::new(ButtonTiming::default());
    // p10: allow R2 -- embassy task: runs for the firmware's life; the watchdog bounds a stall
    loop {
        // Wait for the level opposite to the one last sampled: it returns at
        // once if the pin already differs, so bounce that settles between
        // `sample` and arming the wait cannot hide a press or a release
        // (`wait_for_any_edge` re-reads the pin when it arms).
        let change = async {
            if c.raw_pressed() {
                pin.wait_for_high().await;
            } else {
                pin.wait_for_low().await;
            }
        };
        match c.next_poll() {
            Some(t) => {
                let _ = select(change, Timer::at(Instant::from_millis(t))).await;
            }
            None => change.await,
        }
        if let Some(press) = c.sample(shared::now_ms(), pin.is_low()) {
            defmt::info!("button {}", defmt::Debug2Format(&press));
            shared::post_press(press);
        }
    }
}

/// Battery every 60 s (spec 10.1), averaged over 4 readings.
#[embassy_executor::task]
pub async fn battery_task(mut adc: Saadc<'static, 1>) -> ! {
    adc.calibrate().await;
    let mut smooth: Smoother<4> = Smoother::default();
    // p10: allow R2 -- embassy task: runs for the firmware's life; the watchdog bounds a stall
    loop {
        let mut buf = [0i16; 1];
        adc.sample(&mut buf).await;
        #[cfg(feature = "board-wisblock")]
        let raw_mv = battery::mv_from_raw(buf[0]);
        #[cfg(feature = "board-rev-a")]
        let raw_mv = fw_board::rev_a::vddh_mv_from_raw(buf[0]);
        let mv = smooth.push(raw_mv);
        let percent = battery::percent_from_mv(mv);
        defmt::info!("battery {} mV {}%", mv, percent);
        shared::post(AppEvent::Battery { percent });
        Timer::after_secs(60).await;
    }
}

/// Plays patterns at the buzzer's resonance (RAK18001 4 kHz, MLT-8540H
/// 2.7 kHz); the pin idles low after each sound ([RAK18001-DS] safety note; on
/// rev A it is the driver MOSFET's gate).
#[embassy_executor::task]
pub async fn buzzer_task(mut pwm: SimplePwm<'static>) -> ! {
    let half = pwm.max_duty() / 2;
    // p10: allow R2 -- embassy task: runs for the firmware's life; the watchdog bounds a stall
    loop {
        let pattern = BUZZ.receive().await;
        for step in buzzer::steps(pattern) {
            // embassy-nrf starts the PWM sequence from `set_duty` only while
            // the peripheral is enabled, so enable first.
            pwm.enable();
            pwm.set_duty(0, DutyCycle::normal(half));
            Timer::after_millis(u64::from(step.on_ms)).await;
            // Hold the pin low for a full period, then disable: the pin falls
            // back to its GPIO idle level, low. Duty 0 must be inverted
            // polarity: embassy-nrf's `DutyCycle::normal` output is "high if
            // the counter is at or above the duty value", so `normal(0)` is
            // high all period, DC through the buzzer ([RAK18001-DS]; on rev A
            // the driver MOSFET's gate).
            pwm.set_duty(0, DutyCycle::inverted(0));
            Timer::after_millis(1).await;
            pwm.disable();
            Timer::after_millis(u64::from(step.off_ms).saturating_sub(1)).await;
        }
    }
}
