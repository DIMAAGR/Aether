#!/bin/sh
# sh tasks/evidencias/141/reuse.sh .../activity-*
set -eu
for dir do
  jq -nce --arg session "$(basename "$dir")" --rawfile log "$dir/managed.stderr" \
     --slurpfile trace "$dir/activation.jsonl" --slurpfile metrics /dev/stdin '
    def one: if length == 1 then .[0] else error("missing or duplicate sample in " + $session) end;
    def time($name): [$log | scan($name+" took to complete: ([0-9]+)ms") | .[0]|tonumber] | one;
    def sample($name): [$trace[]|select(.event==$name)]|one;
    def flag($prefix): [$trace[].event|select(startswith($prefix))|ltrimstr($prefix)|tonumber] |
      if length==0 then null else one end;
    (if any($trace[];.event=="user.setup.control") then "setup"
     elif any($trace[];.event=="install.media_metrics.disabled") then "install"
     else "launch" end) as $phase |
    ($log|split("\n")|map(select(startswith("scan-io ")))) as $lines |
    def counts($stage): [$lines[]|scan("^scan-io "+$stage+" ([a-z]+) ([0-9]+) ([0-9]+) ([0-9]+) ([0-9]+)$")|
      {key:.[0],value:(.[1:]|map(tonumber))}] |
      if length!=5 or (from_entries|keys)!=["apk","dso","framework","jar","parser"]
      then error("incomplete "+$stage+" counters in "+$session) else from_entries end;
    (if $phase=="install" then ["apex","system"]
     elif $phase=="setup" then ["apex","cache","system"]
     else ["apex","app","cache","system"] end) as $stages |
    if ($metrics|map(.stage)|sort)!=$stages or any($metrics[];.ok!=true)
    then error("incomplete counters in "+$session) else . end |
    {session:$session,phase:$phase,scan_ms:([$log|scan("Time to scan packages: ([0-9.]+) seconds")|.[0]|tonumber*1000|round]|one),
     pm_ms:time("StartPackageManagerService"),settings_ms:time("PackageManagerTiming: write settings"),
     framework:flag("platform.framework.cache."),directories:(flag("platform.directories.preserved.")//0),
     io:counts("pm"),drain:(if $phase=="install" then null else counts("drain") end),hashes:$metrics,
     server:(if $phase=="install" then null else
       sample("worker.managed.started") as $a|sample("reuse.server.preflight") as $b|
       if $a.pid!=$b.pid or $a.start_ticks!=$b.start_ticks then error("generation") else
       reduce ["faults","pageins","disk_read","disk_write","unix_calls","mach_calls","monotonic_ns"][] as $key
         ({}; .[$key]=($b[$key]-$a[$key])) end end)}
    ' <<EOF
$(cat "$dir"/reuse-*.json)
EOF
done
