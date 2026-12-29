use super::*;

impl<A: App> ActivityAuthority<'_, A> {
    /// The calls of `IActivityManager` about them, one-way ones included.
    pub(in super::super::super) fn provider_call(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        request
            .interface(ACTIVITY_MANAGER)
            .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
        // The driver gives no PID with a one-way call.
        let known = if call.code == REMOVE_PROVIDER {
            self.session_notification(call)
        } else {
            self.session_client(call)
                && FixturePrincipal::matches_visual_context(call.security_context)
        };
        if !known {
            return Err(Refusal::Exception(EX_SECURITY, "caller".into()));
        }
        match call.code {
            REF_PROVIDER => {
                let link = self.link(request)?;
                let stable = request.i32().map_err(malformed)?;
                let unstable = request.i32().map_err(malformed)?;
                finish(request)?;
                let live = link.is_some();
                if let Some((at, index)) = link {
                    let wanted = &mut self.neighbors.known[at].wanted[index];
                    wanted.count(true, stable);
                    wanted.count(false, unstable);
                    self.leave_provider(at, index);
                }
                reply.i32(live.into());
            }
            REMOVE_PROVIDER => {
                let link = self.link(request)?;
                let stable = request.i32().map_err(malformed)? != 0;
                finish(request)?;
                if let Some((at, index)) = link {
                    self.neighbors.known[at].wanted[index].count(stable, -1);
                    self.leave_provider(at, index);
                }
            }
            // r1 looks whether it is so. Here the next use asks for it anew,
            // which is the same when the app was wrong. The notice of the
            // death may still be on its way.
            UNSTABLE_DIED => {
                let link = self.link(request)?;
                finish(request)?;
                if let Some((at, index)) = link {
                    let wanted = &mut self.neighbors.known[at].wanted[index];
                    if wanted.provider.is_some() {
                        (wanted.stable, wanted.unstable) = (0, 0);
                        self.leave_provider(at, index);
                    }
                }
            }
            CHECK_URI => {
                let uri = nullable_uri(request)?;
                let _pid = request.i32().map_err(malformed)?;
                let uid = request.i32().map_err(malformed)? as u32;
                let modes = request.i32().map_err(malformed)?;
                let _user = request.i32().map_err(malformed)?;
                let _token = request.nullable_handle().map_err(malformed)?;
                finish(request)?;
                if uid == self.start.uid {
                    return Err(unanswered("URI permission of the app itself"));
                }
                let granted = uri.is_some_and(|uri| self.granted(uid, &uri, modes));
                reply.i32(if granted { 0 } else { -1 });
            }
            GRANT_URI | REVOKE_URI => {
                let _caller = request.nullable_handle().map_err(malformed)?;
                let package = request.nullable_string().map_err(malformed)?;
                let uri = nullable_uri(request)?
                    .ok_or_else(|| Refusal::Exception(EX_ILLEGAL_ARGUMENT, "null uri".into()))?;
                let modes = request.i32().map_err(malformed)?;
                let _user = request.i32().map_err(malformed)?;
                finish(request)?;
                if call.code == GRANT_URI {
                    let package = package.ok_or_else(|| {
                        Refusal::Exception(EX_ILLEGAL_ARGUMENT, "null target".into())
                    })?;
                    self.grant(package, uri, modes)?;
                } else {
                    self.revoke(package.as_deref(), &uri, modes);
                }
            }
            _ => return Err(unanswered("provider call")),
        }
        Ok(())
    }

    fn link(&self, request: &mut Reader<'_>) -> Result<Option<(usize, usize)>, Refusal> {
        let node = (request.nullable_local_binder().map_err(malformed)?)
            .ok_or_else(|| Refusal::Exception(EX_ILLEGAL_ARGUMENT, "null connection".into()))?;
        let id = node.checked_sub(FIRST_LINK_NODE);
        Ok(
            (self.neighbors.known.iter().enumerate()).find_map(|(at, neighbor)| {
                let index = (neighbor.wanted.iter()).position(|w| Some(u64::from(w.id)) == id)?;
                Some((at, index))
            }),
        )
    }
}

fn nullable_uri(request: &mut Reader<'_>) -> Result<Option<String>, Refusal> {
    match request.i32().map_err(malformed)? {
        0 => Ok(None),
        1 => provider::read_uri(request).map(Some),
        _ => Err(malformed(io::ErrorKind::InvalidData.into())),
    }
}
