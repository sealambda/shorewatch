//! Button, battery and buzzer tasks (spec 7.5, 10.1).

use embassy_futures::select::select;
use embassy_nrf::gpio::Input;
use embassy_nrf::pwm::{DutyCycle, SimplePwm};
use embassy_nrf::saadc::Saadc;
use embassy_time::{Instant, Timer};
use fw_board::battery::{self, Smoother};
use fw_board::button::{ButtonClassifier, ButtonTiming};
use fw_board::buzzer;

use crate::shared::{self, AppEvent, BUZZ};

/// SOS button, active low with the internal pull-up (ADR 0032).
#[embassy_executor::task]
pub async fn button_task(mut pin: Input<'static>) -> ! {
    let mut c = ButtonClassifier::new(ButtonTiming::default());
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
            shared::post(AppEvent::Button(press));
        }
    }
}

/// Battery every 60 s (spec 10.1), averaged over 4 readings.
#[embassy_executor::task]
pub async fn battery_task(mut adc: Saadc<'static, 1>) -> ! {
    adc.calibrate().await;
    let mut smooth: Smoother<4> = Smoother::default();
    loop {
        let mut buf = [0i16; 1];
        adc.sample(&mut buf).await;
        let mv = smooth.push(battery::mv_from_raw(buf[0]));
        let percent = battery::percent_from_mv(mv);
        defmt::info!("battery {} mV {}%", mv, percent);
        shared::post(AppEvent::Battery { percent });
        Timer::after_secs(60).await;
    }
}

/// Plays patterns on the RAK18001 at its 4 kHz resonance; the pin idles
/// low after each sound ([RAK18001-DS] safety note).
#[embassy_executor::task]
pub async fn buzzer_task(mut pwm: SimplePwm<'static>) -> ! {
    let half = pwm.max_duty() / 2;
    loop {
        let pattern = BUZZ.receive().await;
        for step in buzzer::steps(pattern) {
            // embassy-nrf starts the PWM sequence from `set_duty` only while
            // the peripheral is enabled, so enable first.
            pwm.enable();
            pwm.set_duty(0, DutyCycle::normal(half));
            Timer::after_millis(u64::from(step.on_ms)).await;
            // Drive the pin low for a full period before disabling: `disable`
            // keeps the last output level ([RAK18001-DS] wants it low).
            pwm.set_duty(0, DutyCycle::normal(0));
            Timer::after_millis(1).await;
            pwm.disable();
            Timer::after_millis(u64::from(step.off_ms).saturating_sub(1)).await;
        }
    }
}
