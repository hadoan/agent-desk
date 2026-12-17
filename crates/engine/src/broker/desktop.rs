//! Device controls go to the GUI even when a headless worker holds the
//! workspace lock. This endpoint cannot dispatch workspace or team actions.
use super::*;

fn check(q: &CommandRequest) -> Result<(), Fault> {
    if !q.workspace.is_empty() || !q.command.action().desktop_only() {
        return Err(Fault::new(FaultCode::UnknownAction));
    }
    Ok(())
}

impl Local {
    fn desktop_pipe(&self) -> String {
        format!("{}-desktop", self.name)
    }

    pub async fn desktop(&self, q: CommandRequest) -> Result<Reply, Fault> {
        check(&q)?;
        let mut pipe = ClientOptions::new()
            .security_qos_flags(0)
            .open(self.desktop_pipe())
            .map_err(|_| Fault::new(FaultCode::DesktopUnavailable))?;
        identity::verify(&pipe, false, &self.user).map_err(|_| Fault::new(FaultCode::Denied))?;
        let expected = Pending::Command(Expected::for_command(&q.command));
        let id = uid();
        timeout(Duration::from_secs(120), async {
            write(
                &mut pipe,
                Frame {
                    version: 1,
                    id: id.clone(),
                    body: q,
                },
                REQUEST,
            )
            .await?;
            let frame = read(&mut pipe, REPLY)
                .await
                .map_err(|_| Fault::new(FaultCode::InvalidResponse))?;
            match expected.receive(&id, frame)? {
                Completion::Command(reply) => Ok(reply),
                _ => Err(Fault::new(FaultCode::InvalidResponse)),
            }
        })
        .await
        .map_err(|_| Fault::new(FaultCode::Reconcile))?
    }

    pub async fn serve_desktop(
        &self,
        handle: impl Fn(DeskCommand) -> Result<Reply, Fault> + Send + Sync + 'static,
        quit: impl Fn() + Send + Sync + 'static,
    ) -> Answer<()> {
        let handle = Arc::new(handle);
        let name = self.desktop_pipe();
        let mut pipe = identity::bind(&name, &self.user, true).map_err(err)?;
        loop {
            pipe.connect().await.map_err(err)?;
            let next = identity::bind(&name, &self.user, false).map_err(err)?;
            if identity::verify(&pipe, true, &self.user).is_ok() {
                let handler = handle.clone();
                let result = serve_one(pipe, move |q| handler(q)).await;
                if matches!(result, Ok(true)) {
                    quit();
                    return Ok(());
                }
            }
            pipe = next;
        }
    }
}

async fn serve_one(
    mut pipe: NamedPipeServer,
    handle: impl FnOnce(DeskCommand) -> Result<Reply, Fault> + Send + 'static,
) -> Answer<bool> {
    let frame: Frame<CommandRequest> = timeout(Duration::from_secs(3), read(&mut pipe, REQUEST))
        .await
        .map_err(|_| "desktop timeout")??;
    let q = frame.body;
    let result = match check(&q) {
        Err(fault) => Err(fault),
        Ok(()) if q.command.action() == Action::Quit => Ok(Reply::Quit(Box::new(()))),
        Ok(()) => tokio::task::spawn_blocking(move || handle(q.command))
            .await
            .map_err(err)?,
    };
    let quit = matches!(result, Ok(Reply::Quit(_)));
    timeout(
        Duration::from_secs(5),
        write(
            &mut pipe,
            Frame {
                version: 1,
                id: frame.id,
                body: result,
            },
            REPLY,
        ),
    )
    .await
    .map_err(|_| "desktop reply timeout")??;
    let _ = timeout(Duration::from_secs(2), pipe.read_u8()).await;
    Ok(quit)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn device_pipe_is_bound_to_desktop_actions_and_acknowledges_exit() {
        let tmp = tempfile::tempdir().unwrap();
        let user = identity::sid(std::process::id()).unwrap();
        let local = Local {
            root: tmp.path().into(),
            user,
            name: format!(r"\\.\pipe\agentdesk-test-{}", uid()),
            persistent: true,
            leader: Default::default(),
        };
        let server = local.clone();
        let task = tokio::spawn(async move {
            server
                .serve_desktop(
                    |c| {
                        assert_eq!(c.action(), Action::DesktopSettings);
                        Ok(Reply::DesktopSettings(Box::new(
                            responses::DesktopSettings {
                                shortcut: "off".into(),
                                active: false,
                                shortcut_available: true,
                                startup: responses::Startup::Off,
                                cancelled: false,
                            },
                        )))
                    },
                    || {},
                )
                .await
        });
        let q = |c| CommandRequest::new(String::new(), c);
        assert!(local.desktop(q(DeskCommand::Emergency {})).await.is_err());
        timeout(Duration::from_secs(5), async {
            loop {
                match local.desktop(q(DeskCommand::DesktopSettings {})).await {
                    Ok(Reply::DesktopSettings(s)) => {
                        assert_eq!(s.shortcut, "off");
                        break;
                    }
                    Err(f) if f.code == FaultCode::DesktopUnavailable => {
                        sleep(Duration::from_millis(10)).await
                    }
                    _ => panic!("invalid desktop reply"),
                }
            }
            assert!(matches!(
                local.desktop(q(DeskCommand::Quit {})).await,
                Ok(Reply::Quit(_))
            ));
            task.await.unwrap().unwrap();
        })
        .await
        .unwrap();
    }
}
