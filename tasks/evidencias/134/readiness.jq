# jq -nce -f readiness.jq .../activity-*/activation.jsonl
# Process each generation separately. Installation has no user transition.
[inputs | {source:input_filename,row:.}]
| group_by(.source)[]
| (.[0].source | split("/")[-2]) as $session
| map(.row)
| if any(.[]; .event=="install.media_metrics.disabled") then
    if any(.[]; .event=="direct.request" or .event=="core.visual.dispatch" or .event=="activity.spawn")
    then error("launch during installation") else empty end
  else . end
| any(.[]; .event=="user.setup.control") as $setup
| ["direct.request","storage.handler.ready","activity.idle.confirmed","user.unlock.observed",
   "worker.installer.before_unlock"] as $base
| ["core.visual.dispatch","worker.installer.before_dispatch"] as $dispatch
| ["shell.wait.end","activity.spawn","user.setup","user.login.committed","session.readiness.withdrawn"] as $end
| ($base + $dispatch + $end) as $keys
| ($base + (if $setup then ["shell.wait.end","user.setup"] else $dispatch+["shell.wait.end","activity.spawn"] end)
   + $end[-2:]) as $expected
| map(select(.event as $name | $keys | index($name))) as $rows
| ($rows | map(.monotonic_ns)) as $t
| if ($rows|map(.event)) != $expected or ($t|sort)!=$t or any($t[]; type!="number" or .<=0)
     or .[-1].event!="session.readiness.withdrawn"
  then error("invalid readiness sequence "+$session) else . end
| {session:$session,setup:$setup,storage_ns:($t[1]-$t[0]),idle_ns:($t[2]-$t[1]),
   unlock_ns:($t[3]-$t[2]),notify_ns:($t[4]-$t[3]),
   changed:map(.event|select(startswith("user.settings."))|split(".")[2])}
