use super::*;

impl Asked {
    /// `JobInfo(Parcel)`. `None` for a job that this session cannot keep, and
    /// why.
    pub(super) fn read(
        call: &Call<'_>,
        r: &mut Reader<'_>,
    ) -> io::Result<Result<Self, &'static str>> {
        let start = r.position() as usize;
        let id = r.i32()?;
        let extras = PrivateExtras::read(r)?.unwrap_or_default();
        let transient = PrivateExtras::read(r)?.unwrap_or_default();
        if !call.objects.is_empty() {
            return Ok(Err("extras with objects"));
        }
        if r.i32()? != 0 {
            return Ok(Err("clip data"));
        }
        if r.nullable_string()?.as_deref() != Some(COMPONENT) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let component = (r.string()?, r.string()?);
        let constraints = r.i32()?;
        if r.i32()? > 0 {
            return Ok(Err("content trigger"));
        }
        let _content_delays = [r.i64()?, r.i64()?];
        let network = match r.i32()? {
            0 => None,
            _ => match Capabilities::read(r) {
                Err(error) if error.kind() == io::ErrorKind::Unsupported => {
                    return Ok(Err("network request"));
                }
                read => {
                    let network = read?;
                    // Legacy type, request id and its kind.
                    let _ = (r.i32()?, r.i32()?, r.string()?);
                    Some(network)
                }
            },
        };
        let _bytes = [r.i64()?, r.i64()?, r.i64()?];
        let [latency, delay] = [r.i64()?, r.i64()?];
        let [periodic, persisted] = [r.i32()? == 1, r.i32()? == 1];
        let [interval, flex] = [r.i64()?, r.i64()?];
        let backoff = (r.i64()?, r.i32()?);
        let [_early, late] = [r.i32()? == 1, r.i32()? == 1];
        let _bias = r.i32()?;
        let _priority = r.i32()?;
        let flags = r.i32()?;
        let tags = r.i32()?;
        if !(0..=32).contains(&tags) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        for _ in 0..tags {
            r.string()?;
        }
        r.nullable_string()?;
        if flags & FLAG_USER_INITIATED != 0 {
            return Ok(Err("started by the user"));
        }
        // `JobInfo.getIntervalMillis` and `getFlexMillis`.
        let period = periodic.then(|| {
            let interval = interval.max(MIN_PERIOD);
            let flex = flex.max(interval / 20).max(MIN_FLEX).min(interval);
            (interval, flex)
        });
        Ok(Ok(Self {
            parcel: call.parcel[start..r.position() as usize].to_vec(),
            id,
            extras,
            transient,
            component,
            constraints,
            network,
            latency: latency.max(0),
            deadline: (late && !periodic).then_some(delay.max(0)),
            period,
            persisted,
            backoff,
            flags,
        }))
    }
}

impl Job {
    /// `JobParameters.writeToParcel`.
    pub(super) fn parameters(&self, run: &Run, now: i64, network: Option<i32>) -> Parcel {
        let mut w = Writer::default();
        let mut objects = Vec::new();
        w.interface(SERVICE).i32(1).i32(self.asked.id);
        write_optional(&mut w, self.namespace.as_deref());
        self.asked.extras.write(&mut w);
        self.asked.transient.write(&mut w);
        w.i32(0); // clip data
        push_binder(&mut w, &mut objects, FIRST_JOB_NODE + run.id);
        w.i32(self.expired(now).into());
        w.i32((self.asked.flags & FLAG_EXPEDITED != 0).into())
            .i32(0);
        w.i32(-1).i32(-1); // what triggered it
        match network.filter(|_| self.asked.network.is_some()) {
            Some(id) => w.i32(1).i32(id),
            None => w.i32(0),
        };
        match run.stopping.map(Stop::reasons) {
            Some((reason, internal, text)) => w.i32(reason).i32(internal).string(text),
            None => w.i32(0).i32(-1).i32(-1),
        };
        Parcel::new(w.bytes, objects)
    }
}

fn write_optional(w: &mut Writer, text: Option<&str>) {
    match text {
        Some(text) => w.string(text),
        None => w.i32(-1),
    };
}

/// A `ParceledListSlice<JobInfo>`, whole.
fn write_jobs(w: &mut Writer, jobs: &[&Job]) {
    w.i32(1).i32(jobs.len() as i32);
    if !jobs.is_empty() {
        w.string(JOB_INFO);
    }
    for job in jobs {
        w.i32(1).bytes.extend_from_slice(&job.asked.parcel);
    }
}

impl<A: App> ActivityAuthority<'_, A> {
    pub(in super::super) fn job_call(&mut self, call: &Call<'_>) -> Parcel {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        let mut reply = Writer::default();
        reply.i32(0);
        if let Err(Refusal::Exception(exception, reason)) =
            self.job_request(call, &mut request, &mut reply)
        {
            eprintln!("jobs: code={}: {reason}", call.code);
            reply = Writer::default();
            reply.i32(exception).string(&reason).i32(0);
        }
        Parcel::new(reply.bytes, Vec::new())
    }

    fn job_request(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        (request.interface(DESCRIPTOR)).map_err(|_| denied("interface"))?;
        let namespace = match call.code {
            CANCEL_ALL | GET_ALL_PENDING => None,
            _ => request.nullable_string().map_err(malformed)?,
        };
        if matches!(call.code, SCHEDULE | ENQUEUE) {
            if request.i32().map_err(malformed)? != 1 {
                return Err(Refusal::Exception(EX_NULL_POINTER, "null job".into()));
            }
            let result = self.schedule_job(call, namespace, request)?;
            reply.i32(result);
            return Ok(());
        }
        let id = match call.code {
            CANCEL | GET_PENDING | GET_PENDING_REASON => request.i32().map_err(malformed)?,
            _ => 0,
        };
        if !request.is_empty() || !call.objects.is_empty() {
            return Err(malformed(io::ErrorKind::InvalidData.into()));
        }
        let namespace = namespace.as_deref();
        match call.code {
            CANCEL => self.cancel_jobs(|job| job.is(namespace, id))?,
            CANCEL_ALL => self.cancel_jobs(|_| true)?,
            CANCEL_ALL_IN_NAMESPACE => {
                self.cancel_jobs(|job| job.namespace.as_deref() == namespace)?;
            }
            GET_ALL_PENDING => {
                let mut spaces: Vec<Option<&str>> = Vec::new();
                for job in self.jobs.pending() {
                    if !spaces.contains(&job.namespace.as_deref()) {
                        spaces.push(job.namespace.as_deref());
                    }
                }
                reply.i32(spaces.len() as i32);
                // Keep first-seen namespace order and reuse one scratch list
                // of borrowed jobs across all slices of the same reply.
                let mut group = Vec::new();
                for space in spaces {
                    write_optional(reply, space);
                    group.clear();
                    let inside = |job: &&Job| job.namespace.as_deref() == space;
                    group.extend(self.jobs.pending().filter(inside));
                    write_jobs(reply, &group);
                }
            }
            GET_ALL_PENDING_IN_NAMESPACE => {
                let inside = |job: &&Job| job.namespace.as_deref() == namespace;
                write_jobs(
                    reply,
                    &self.jobs.pending().filter(inside).collect::<Vec<_>>(),
                );
            }
            GET_PENDING => match self.jobs.pending().find(|job| job.is(namespace, id)) {
                Some(job) => reply.i32(1).bytes.extend_from_slice(&job.asked.parcel),
                None => {
                    reply.i32(0);
                }
            },
            GET_PENDING_REASON => {
                let now = elapsed()?;
                let met = |asked: &Capabilities| {
                    (self.facades.as_ref()).is_some_and(|f| f.network_has(asked))
                };
                let job = self.jobs.pending().find(|job| job.is(namespace, id));
                reply.i32(match job {
                    None => REASON_INVALID_JOB_ID,
                    Some(job) if job.run.is_some() => REASON_EXECUTING,
                    Some(job) => job.waits(now, met).unwrap_or(REASON_UNDEFINED),
                });
            }
            CAN_RUN_USER_INITIATED => {
                if namespace != Some(self.start.bind.package_name.as_str()) {
                    return Err(denied("job package outside session"));
                }
                reply.i32(0);
            }
            code => return Err(unanswered(format!("job scheduler code {code}"))),
        }
        Ok(())
    }

    fn schedule_job(
        &mut self,
        call: &Call<'_>,
        namespace: Option<String>,
        request: &mut Reader<'_>,
    ) -> Result<i32, Refusal> {
        let illegal = |reason: String| Refusal::Exception(EX_ILLEGAL_ARGUMENT, reason);
        let refused = |why: &str| {
            eprintln!("jobs: not scheduled: {why}");
            Ok(RESULT_FAILURE)
        };
        if self.start.background {
            return refused("no window");
        }
        if call.code == ENQUEUE {
            return refused("a queue of work");
        }
        let asked = match Asked::read(call, request).map_err(malformed)? {
            Ok(asked) => asked,
            Err(why) => return refused(why),
        };
        if !request.is_empty() {
            return Err(malformed(io::ErrorKind::InvalidData.into()));
        }
        // `enforceValidJobRequest`.
        let (package, class) = &asked.component;
        let service = Intent {
            component: Some(asked.component.clone()),
            ..Default::default()
        };
        let Some((_, info)) = self.service_info(&service)? else {
            return Err(illegal(format!("No such service {package}/{class}")));
        };
        if info.permission.as_deref() != Some(BIND_JOB_SERVICE) {
            return Err(illegal(format!(
                "Scheduled service {package}/{class} does not require {BIND_JOB_SERVICE} permission"
            )));
        }
        if asked.persisted && !self.job_permission(BOOT_COMPLETED)? {
            return Err(illegal(format!(
                "Requested job cannot be persisted without holding {BOOT_COMPLETED} permission"
            )));
        }
        if asked.network.is_some()
            && self.start.bind.info.target_sdk_version >= UPSIDE_DOWN_CAKE
            && !self.job_permission(NETWORK_STATE)?
        {
            return Err(denied(&format!(
                "{NETWORK_STATE} required for jobs with a connectivity constraint"
            )));
        }
        let same = |job: &Job| job.is(namespace.as_deref(), asked.id);
        if !self.jobs.pending().any(same) && self.jobs.pending().count() >= MAX_JOBS {
            return Err(Refusal::Exception(
                EX_ILLEGAL_STATE,
                format!("Apps may not schedule more than {MAX_JOBS} distinct jobs"),
            ));
        }
        let now = elapsed()?;
        self.cancel_jobs(same)?;
        self.jobs.all.push(Job::new(namespace, asked, now));
        Ok(RESULT_SUCCESS)
    }

    fn job_permission(&self, name: &str) -> Result<bool, Refusal> {
        let uid = self.start.uid;
        let answer = self.start.permissions.check(Some(name), uid, 0, uid);
        Ok(answer.map_err(|error| unanswered(error.to_string()))? == 0)
    }
}
