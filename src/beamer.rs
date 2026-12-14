use anyhow::Result;
use esp_idf_svc::hal::delay::FreeRtos;
use esp_idf_svc::hal::rmt::config::TransmitConfig;
use esp_idf_svc::hal::rmt::encoder::{self, CopyEncoder};
use esp_idf_svc::hal::rmt::{PinState, Pulse, PulseTicks, Symbol, TxChannelDriver};
use std::time::{Duration, Instant};

// IR Signal der Fernbedienung
const IR_DATA_BEAMER: u32 = 0xC12FE817;

pub struct Beamer<'a> {
    // fertigen Treiber speichern:
    tx_driver: TxChannelDriver<'a>,
    // Cooldown Timer:
    blocked_until: Option<Instant>,
}

impl<'a> Beamer<'a> {
    // Konstruktor nimmt fertigen Treiber entgegen:
    pub fn new(tx_driver: TxChannelDriver<'a>) -> Self {
        Self {
            tx_driver,
            blocked_until: None,
        }
    }

    // Beamer einschalten:
    pub fn turn_on(&mut self) -> Result<()> {
        self.check_blocked()?;
        self.send_nec(IR_DATA_BEAMER, 3)?;
        self.blocked_until = Some(Instant::now() + Duration::from_secs(30));
        Ok(())
    }

    // Beamer ausschalten:
    pub fn turn_off(&mut self) -> Result<()> {
        self.check_blocked()?;
        self.send_nec(IR_DATA_BEAMER, 3)?;
        FreeRtos::delay_ms(2000);
        self.send_nec(IR_DATA_BEAMER, 3)?;
        self.blocked_until = Some(Instant::now() + Duration::from_secs(5));
        Ok(())
    }

    // Hilfsfunktion senden der Signale
    fn send_nec(&mut self, command: u32, repeats: usize) -> Result<()> {
        let mut encoder = CopyEncoder::new()?;
        let tx_config = TransmitConfig::default();
        let mut symbols = Vec::with_capacity(34 + repeats * 2);

        symbols.push(Symbol::new(
            Pulse::new(PinState::High, PulseTicks::new(9000)?),
            Pulse::new(PinState::Low, PulseTicks::new(4500)?),
        ));

        for i in (0..32).rev() {
            let bit = (command >> i) & 1;
            let mark = Pulse::new(PinState::High, PulseTicks::new(560)?);
            let space = Pulse::new(
                PinState::Low,
                if bit == 1 {
                    PulseTicks::new(1690)?
                } else {
                    PulseTicks::new(560)?
                },
            );
            symbols.push(Symbol::new(mark, space));
        }

        symbols.push(Symbol::new(
            Pulse::new(PinState::High, PulseTicks::new(560)?),
            Pulse::new(PinState::Low, PulseTicks::new(1000)?),
        ));

        self.tx_driver
            .send_and_wait(&mut encoder, &symbols, &tx_config)?;

        if repeats > 0 {
            let repeat_symbol = [
                Symbol::new(
                    Pulse::new(PinState::High, PulseTicks::new(9000)?),
                    Pulse::new(PinState::Low, PulseTicks::new(2250)?),
                ),
                Symbol::new(
                    Pulse::new(PinState::High, PulseTicks::new(9000)?),
                    Pulse::new(PinState::Low, PulseTicks::new(1000)?),
                ),
            ];

            FreeRtos::delay_ms(40);

            for i in 0..repeats {
                self.tx_driver
                    .send_and_wait(&mut encoder, &repeat_symbol, &tx_config)?;
                if i + 1 < repeats {
                    FreeRtos::delay_ms(96);
                }
            }
        }
        Ok(())
    }

    fn check_blocked(&self) -> Result<()> {
        if let Some(until) = self.blocked_until {
            let now = Instant::now();
            if now < until {
                let rest = until.duration_since(now).as_secs_f32();
                anyhow::bail!("Beamer blocked for another {:.1} s", rest);
            }
        }
        Ok(())
    }
}
