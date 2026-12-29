//! Supervise the hosted authority. Keep cleanup beside monitor so a failed
//! transition reaps every service while its Binder driver is still alive.
use super::*;

impl Drop for Broker {
    fn drop(&mut self) {
        // The authority plays the kernel driver, which outlives every service
        // process. Fields drop in declaration order, which would reap the
        // authority first: a service thread still in joinThreadPool then reads
        // EIO and libbinder aborts it. Reap the services while it is alive.
        self.services.clear();
    }
}

impl Broker {
    pub(in super::super) fn supervise(mut self) -> io::Result<()> {
        let Some(compiler) = self.artd.take() else {
            return self.monitor();
        };
        let installer = self.installer.take().ok_or(io::ErrorKind::InvalidData)?;
        let server = self.managed.take().ok_or(io::ErrorKind::InvalidData)?;
        std::thread::scope(|scope| {
            let managed = scope.spawn(move || server.serve());
            let shell = scope.spawn(move || installer.serve());
            let worker = scope.spawn(move || compiler.serve());
            // monitor consumes the broker guard, closing the compiler channel
            // even when the adapter disconnects early.
            let result = self.monitor();
            let compiled = worker
                .join()
                .map_err(|_| io::Error::other("artd supervisor failed"))?;
            let installed = shell
                .join()
                .map_err(|_| io::Error::other("installer supervisor failed"))?;
            let served = managed
                .join()
                .map_err(|_| io::Error::other("server supervisor failed"))?;
            result.and(compiled).and(installed).and(served)
        })
    }

    fn monitor(mut self) -> io::Result<()> {
        // One monitor blocks on all control sockets. Only the requested
        // service can transition. All live guards reap on early return.
        loop {
            let interests: Vec<_> = std::iter::once(&self.control)
                .chain(self.services.iter().map(|service| &service.control))
                .map(|channel| fd_events::Interest {
                    fd: channel.as_fd(),
                    read: true,
                    write: false,
                })
                .collect();
            let events = match fd_events::poll(&interests, None) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                result => result?,
            };
            for (index, event) in events.into_iter().enumerate().rev() {
                if !event.read && !event.error && !event.hangup && !event.invalid {
                    continue;
                }
                if index == 0 {
                    let mut op = [0];
                    self.control.read_exact(&mut op)?;
                    if services::request(&mut self.control, &mut self.child, false, op[0])? {
                        if !self.services.is_empty() {
                            return Err(io::Error::other("Binder exited with pending services"));
                        }
                        return Ok(());
                    }
                } else if self.services[index - 1].advance(&self.grants)? {
                    self.services.swap_remove(index - 1);
                }
            }
        }
    }
}
