use crate::live_gate::{STEAM_PRODUCT, STEAM_RC};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Operation {
    Product,
    RemoteControl,
    Ping,
    Trial,
}

impl Operation {
    fn expected(self) -> &'static str {
        match self {
            Self::Product => STEAM_PRODUCT,
            Self::RemoteControl => STEAM_RC,
            Self::Ping => "acknowledged",
            Self::Trial => "false",
        }
    }
}

trait Session {
    async fn observe(&mut self, operation: Operation) -> Result<String, ()>;
    async fn shutdown(&mut self) -> Result<(), ()>;
}

#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Pass(&'static str),
    QueryFailed,
    ObservationMismatch,
    SettlementUnconfirmed,
}

async fn observe_and_close(session: &mut impl Session, operation: Operation) -> Outcome {
    let result = session.observe(operation).await;
    if session.shutdown().await.is_err() {
        return Outcome::SettlementUnconfirmed;
    }
    match result {
        Ok(value) if value == operation.expected() => Outcome::Pass(operation.expected()),
        Ok(_) => Outcome::ObservationMismatch,
        Err(()) => Outcome::QueryFailed,
    }
}

#[cfg(all(windows, target_arch = "x86_64"))]
impl Session for soundpad_sdk::Client {
    async fn observe(&mut self, operation: Operation) -> Result<String, ()> {
        match operation {
            Operation::Product => self.product_version().await.map(|value| value.to_string()),
            Operation::RemoteControl => self
                .remote_control_version()
                .await
                .map(|value| value.to_string()),
            Operation::Ping => self.ping().await.map(|()| "acknowledged".to_owned()),
            Operation::Trial => self.is_trial().await.map(|value| value.to_string()),
        }
        .map_err(|_| ())
    }

    async fn shutdown(&mut self) -> Result<(), ()> {
        soundpad_sdk::Client::shutdown(self).await.map_err(|_| ())
    }
}

#[cfg(all(windows, target_arch = "x86_64"))]
pub(super) fn run_live(operation: Operation) {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap_or_else(|_| panic!("M8_CASE_FAILED runtime"));
    rt.block_on(async {
        println!("M8_CONNECT");
        let mut client = soundpad_sdk::Client::connect()
            .await
            .unwrap_or_else(|_| panic!("M8_CASE_FAILED connect"));
        let outcome = observe_and_close(&mut client, operation).await;
        assert_ne!(
            outcome,
            Outcome::SettlementUnconfirmed,
            "M8_CASE_FAILED shutdown"
        );
        println!("M8_SETTLEMENT confirmed");
        match outcome {
            Outcome::Pass(value) => println!("M8_RESULT {value}"),
            Outcome::QueryFailed => panic!("M8_CASE_FAILED query"),
            Outcome::ObservationMismatch => panic!("M8_CASE_FAILED observation_mismatch"),
            Outcome::SettlementUnconfirmed => unreachable!("settlement checked before reporting"),
        }
    });
}

#[test]
fn live_case_scripted_dispatch_and_cleanup() {
    struct Script {
        operations: Vec<Operation>,
        closed: usize,
        response: Result<String, ()>,
        shutdown: Result<(), ()>,
    }
    impl Session for Script {
        async fn observe(&mut self, operation: Operation) -> Result<String, ()> {
            self.operations.push(operation);
            self.response.clone()
        }
        async fn shutdown(&mut self) -> Result<(), ()> {
            self.closed += 1;
            self.shutdown
        }
    }
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    for operation in [
        Operation::Product,
        Operation::RemoteControl,
        Operation::Ping,
        Operation::Trial,
    ] {
        for (response, shutdown, expected) in [
            (
                Ok(operation.expected().to_owned()),
                Ok(()),
                Outcome::Pass(operation.expected()),
            ),
            (
                Ok("unexpected fixture".to_owned()),
                Ok(()),
                Outcome::ObservationMismatch,
            ),
            (Err(()), Ok(()), Outcome::QueryFailed),
            (
                Ok(operation.expected().to_owned()),
                Err(()),
                Outcome::SettlementUnconfirmed,
            ),
        ] {
            let mut script = Script {
                operations: Vec::new(),
                closed: 0,
                response,
                shutdown,
            };
            assert_eq!(
                rt.block_on(observe_and_close(&mut script, operation)),
                expected
            );
            assert_eq!(script.operations, [operation]);
            assert_eq!(script.closed, 1);
        }
    }
}
