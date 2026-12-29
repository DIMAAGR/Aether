use super::*;

impl Results {
    pub(super) fn read(request: &mut Reader<'_>) -> Result<Self, Refusal> {
        let code = request.i32().map_err(malformed)?;
        let data = request.nullable_string().map_err(malformed)?;
        let extras = match request.i32().map_err(malformed)? {
            0 => None,
            1 => PrivateExtras::read(request).map_err(malformed)?,
            _ => return Err(invalid()),
        };
        Ok(Self { code, data, extras })
    }

    /// Binders inside, which would not survive the way.
    fn references(&self) -> bool {
        (self.extras.as_ref()).is_some_and(|extras| {
            !extras.handles().is_empty() || extras.nodes().iter().any(|node| *node != 0)
        })
    }

    pub(super) fn write(&self, w: &mut Writer) {
        w.i32(self.code);
        match &self.data {
            Some(data) => w.string(data),
            None => w.i32(-1),
        };
        match &self.extras {
            Some(extras) => {
                w.i32(1);
                extras.write(w);
            }
            None => {
                w.i32(0);
            }
        }
    }
}

impl<A: App> ActivityAuthority<'_, A> {
    /// `IApplicationThread.scheduleReceiver` or `scheduleRegisteredReceiver`.
    pub(super) fn schedule_receiver(
        &mut self,
        target: &Target,
        delivery: &Delivery<'_>,
    ) -> Result<(), Refusal> {
        let Some(process) = self.host_of(target) else {
            return Ok(());
        };
        let (code, parcel) = self.receiver_parcel(target, delivery);
        self.send_in(&process, code, parcel)
    }

    fn receiver_parcel(&self, target: &Target, delivery: &Delivery<'_>) -> (u32, Parcel) {
        let mut w = Writer::default();
        let mut objects = Vec::new();
        w.interface(bind::DESCRIPTOR);
        match target {
            Target::Registered { receiver, .. } => {
                w.handle(&mut objects, *receiver);
                w.i32(1);
                delivery.intent.write(&mut w);
                delivery.results.write(&mut w);
                w.i32(i32::from(delivery.ordered));
                w.i32(i32::from(delivery.sticky));
            }
            Target::Declared(info) => {
                let class = info.component.item.name.clone().unwrap_or_default();
                let mut intent = delivery.intent.clone();
                intent.component = Some((self.start.bind.package_name.clone(), class));
                w.i32(1);
                intent.write(&mut w);
                w.i32(1);
                info.write_to(&mut w);
                w.i32(1);
                self.start.bind.compat.write(&mut w);
                delivery.results.write(&mut w);
                w.i32(i32::from(delivery.ordered));
            }
        }
        w.i32(i32::from(delivery.assumed));
        w.i32(0).i32(PROCESS_STATE_TOP).i32(-1).i32(-1);
        let code = match target {
            Target::Registered { .. } => SCHEDULE_REGISTERED,
            Target::Declared(_) => SCHEDULE_RECEIVER,
        };
        (code, Parcel::new(w.bytes, objects))
    }

    /// The process where the receiver runs.
    fn host_of(&self, target: &Target) -> Option<String> {
        let main = &self.start.bind.process_name;
        match target {
            Target::Registered { pid, .. } if *pid == self.start.pid => Some(main.clone()),
            Target::Registered { pid, .. } => self.companions.name(*pid).map(str::to_owned),
            Target::Declared(info) => Some(
                (info.component.process_name.as_ref())
                    .unwrap_or(main)
                    .clone(),
            ),
        }
    }

    pub(super) fn send_broadcast(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        let _feature = request.nullable_string().map_err(malformed)?;
        let intent = Self::intent(request)?;
        let _type = request.nullable_string().map_err(malformed)?;
        let result_to = request.nullable_handle().map_err(malformed)?;
        let results = Results::read(request)?;
        if results.references() {
            return Err(unanswered("objects in the first result of a broadcast"));
        }
        let required = strings(request)?;
        let excluded = strings(request)?;
        let _packages = strings(request)?;
        let _operation = request.i32().map_err(malformed)?;
        if request.i32().map_err(malformed)? != 0 {
            bundle::envelope(request).map_err(malformed)?;
        }
        let ordered = request.i32().map_err(malformed)? != 0;
        let sticky = request.i32().map_err(malformed)? != 0;
        let user = request.i32().map_err(malformed)?;
        finish(request)?;
        if sticky || !matches!(user, -2..=0) {
            return Err(unanswered("sticky broadcast or one for another user"));
        }
        if !ordered && result_to.is_none() {
            return self.deliver_broadcast(&intent, &required, &excluded);
        }
        if self.broadcasts.confirmed.len() >= MAX_CONFIRMED {
            return Err(unanswered("too many broadcasts wait for an answer"));
        }
        let mut targets = self.receivers_of(&intent, &required, &excluded)?;
        // Stable, so a registered one precedes a declared one of its priority.
        targets.sort_by_key(|(priority, _)| std::cmp::Reverse(*priority));
        if let Some(handle) = result_to {
            self.services.hold(self.app, handle)?;
        }
        self.broadcasts.confirmed.push(Confirmed {
            intent,
            ordered,
            results,
            result_to: result_to.map(|receiver| Target::Registered {
                receiver,
                pid: call.pid,
            }),
            targets: targets.into_iter().map(|(_, target)| target).collect(),
            waiting: Vec::new(),
        });
        self.advance_broadcasts();
        Ok(())
    }

    /// `finishReceiver`, one-way, so only the thread says which process it is.
    pub(in super::super) fn receiver_finished(&mut self, call: &Call<'_>) -> Result<(), Refusal> {
        let denied = |reason: &str| Refusal::Exception(EX_SECURITY, reason.into());
        if !self.session_notification(call) {
            return Err(denied("receiver outside the admitted session"));
        }
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request
            .interface(ACTIVITY_MANAGER)
            .map_err(|_| denied("interface"))?;
        let thread = request.handle().map_err(malformed)?;
        let mut results = Results::read(&mut request)?;
        let abort = request.i32().map_err(malformed)? != 0;
        let _flags = request.i32().map_err(malformed)?;
        finish(&request)?;
        let process = if self.thread == Some(thread) {
            self.start.bind.process_name.clone()
        } else {
            (self.companions.of_thread(thread))
                .ok_or_else(|| denied("unknown application thread"))?
                .to_owned()
        };
        // It answers what it was given first, and that one was given up.
        if let Some(at) = self.broadcasts.late.iter().position(|p| *p == process) {
            self.broadcasts.late.swap_remove(at);
            return Ok(());
        }
        if results.references() {
            eprintln!("broadcasts: the result of a receiver loses its objects");
            results.extras = None;
        }
        let Some((record, at)) = (self.broadcasts.confirmed.iter_mut()).find_map(|record| {
            let at = record.waiting.iter().position(|(p, _)| *p == process)?;
            Some((record, at))
        }) else {
            return Ok(()); // as r1, "no active broadcast"
        };
        record.waiting.swap_remove(at);
        if record.ordered {
            record.results = results;
            if abort && record.intent.flags & NO_ABORT == 0 {
                record.targets.clear();
            }
        }
        self.advance_broadcasts();
        Ok(())
    }

    /// A process that ended answers nothing. The next receiver goes on with the
    /// result as it was.
    pub(in super::super) fn receivers_ended(&mut self, process: &str) {
        self.broadcasts.late.retain(|late| late != process);
        for record in &mut self.broadcasts.confirmed {
            record.waiting.retain(|(waiting, _)| waiting != process);
        }
        self.advance_broadcasts();
    }

    /// Give up the receivers that did not answer in time, and say when the next
    /// one is due.
    pub(in super::super) fn attend_broadcasts(&mut self) -> Option<Instant> {
        let now = Instant::now();
        let late = &mut self.broadcasts.late;
        let before = late.len();
        for record in &mut self.broadcasts.confirmed {
            record.waiting.retain_mut(|(process, due)| {
                if *due > now {
                    return true;
                }
                eprintln!("broadcasts: a receiver of {process} did not finish in time");
                // Each timeout consumes one future reply, even for the
                // same process. Transfer its name before removing the slot.
                late.push(std::mem::take(process));
                false
            });
        }
        if late.len() != before {
            self.advance_broadcasts();
        }
        (self.broadcasts.confirmed.iter())
            .flat_map(|record| record.waiting.iter().map(|(_, due)| *due))
            .min()
    }

    /// `BroadcastQueue`: a process handles one confirmed delivery at a time. An
    /// ordered broadcast waits for each receiver before the next.
    fn advance_broadcasts(&mut self) {
        let mut at = 0;
        while at < self.broadcasts.confirmed.len() {
            while let Some((next, process)) = self.next_receiver(at) {
                let target = self.broadcasts.confirmed[at].targets.remove(next);
                let Some(process) = process else {
                    continue;
                };
                let record = &self.broadcasts.confirmed[at];
                let limit = if record.intent.flags & FOREGROUND == 0 {
                    BACKGROUND_TIMEOUT
                } else {
                    FOREGROUND_TIMEOUT
                };
                let delivery = Delivery {
                    intent: &record.intent,
                    results: &record.results,
                    ordered: record.ordered,
                    sticky: false,
                    assumed: false,
                };
                // next_receiver just resolved this process. Finish encoding
                // from borrowed state before send_in can mutate the session.
                let (code, parcel) = self.receiver_parcel(&target, &delivery);
                match self.send_in(&process, code, parcel) {
                    Ok(()) => (self.broadcasts.confirmed[at].waiting)
                        .push((process, Instant::now() + limit)),
                    Err(Refusal::Exception(_, reason)) => {
                        eprintln!("broadcasts: receiver skipped: {reason}");
                    }
                }
            }
            let record = &self.broadcasts.confirmed[at];
            if !record.targets.is_empty() || !record.waiting.is_empty() {
                at += 1;
                continue;
            }
            let record = self.broadcasts.confirmed.remove(at);
            let Some(target) = record.result_to else {
                continue;
            };
            let delivery = Delivery {
                intent: &record.intent,
                results: &record.results,
                ordered: false,
                sticky: false,
                assumed: true,
            };
            if let Err(Refusal::Exception(_, reason)) = self.schedule_receiver(&target, &delivery) {
                eprintln!("broadcasts: result not delivered: {reason}");
            }
            if let Target::Registered { receiver, .. } = target {
                self.services.release(self.app, receiver);
            }
        }
    }

    /// The receiver whose turn it is, without a process if it is gone.
    fn next_receiver(&self, at: usize) -> Option<(usize, Option<String>)> {
        let record = &self.broadcasts.confirmed[at];
        if record.ordered && !record.waiting.is_empty() {
            return None;
        }
        let eligible = if record.ordered {
            1
        } else {
            record.targets.len()
        };
        (record.targets.iter().take(eligible).enumerate()).find_map(|(index, target)| {
            let process = match target {
                Target::Registered { receiver, .. }
                    if !self
                        .broadcasts
                        .filters
                        .iter()
                        .any(|f| f.receiver == *receiver) =>
                {
                    None
                }
                target => self.host_of(target),
            };
            let busy = process.as_ref().is_some_and(|process| {
                (self.broadcasts.confirmed.iter())
                    .any(|other| other.waiting.iter().any(|(waiting, _)| waiting == process))
            });
            (!busy).then_some((index, process))
        })
    }

    /// Who gets the Intent, each with its priority: those registered, in the
    /// order they registered, then those declared.
    fn receivers_of(
        &self,
        intent: &Intent,
        required: &[String],
        excluded: &[String],
    ) -> Result<Vec<(i32, Target)>, Refusal> {
        const REGISTERED_ONLY: i32 = 0x4000_0000;
        let own = |package: &String| *package == self.start.bind.package_name;
        if !intent.package.as_ref().is_none_or(own)
            || !(intent.component.as_ref()).is_none_or(|(package, _)| own(package))
        {
            return Ok(Vec::new());
        }
        let uid = self.start.uid;
        let granted = |permission: &String| {
            (self.start.permissions)
                .check(Some(permission), uid, 0, uid)
                .is_ok_and(|result| result == 0)
        };
        if !required.iter().all(granted) || excluded.iter().any(granted) {
            return Ok(Vec::new());
        }
        let declared = match &self.start.packages {
            Some(packages) if intent.flags & REGISTERED_ONLY == 0 => packages
                .own_receivers(&self.start.bind.info, intent)
                .map_err(|error| unanswered(error.to_string()))?,
            _ => Vec::new(),
        };
        let registered = (self.broadcasts.filters.iter())
            .filter(|_| intent.component.is_none())
            .filter(|f| f.accepts(intent) && f.permission.iter().all(granted))
            .map(|filter| {
                let (receiver, pid) = (filter.receiver, filter.pid);
                (filter.priority, Target::Registered { receiver, pid })
            });
        let declared = (declared.into_iter())
            .map(|(priority, info)| (priority, Target::Declared(Box::new(info))));
        Ok(registered.chain(declared).collect())
    }

    pub(in super::super) fn deliver_broadcast(
        &mut self,
        intent: &Intent,
        required: &[String],
        excluded: &[String],
    ) -> Result<(), Refusal> {
        let delivery = Delivery {
            intent,
            results: &Results::default(),
            ordered: false,
            sticky: false,
            assumed: true,
        };
        for (_, target) in self.receivers_of(intent, required, excluded)? {
            let sent = self.schedule_receiver(&target, &delivery);
            let main = self.host_of(&target).is_some_and(|p| self.is_main(&p));
            if main || matches!(target, Target::Registered { .. }) {
                sent?;
            } else if let Err(Refusal::Exception(_, reason)) = sent {
                eprintln!("broadcasts: {reason}");
            }
        }
        Ok(())
    }
}
