#!/bin/sh
set -eu
for dir do
  jq -RncMe --arg session "$(basename "$dir")" '
    [inputs | select(startswith("visual-io ")) | split(" ") |
      if length != 12 then error("malformed visual sample") else
      .[1] as $stage | .[2] as $group | (.[3:]|map(tonumber)) as $n |
      if any($n[]; .<0 or floor!=.) or $n[0]<1
        or ($group=="hwui" and $n[0]!=195)
        or ($n[1]>$n[0] or $n[2]>$n[0] or $n[3]>$n[0])
        or ($n[1]>$n[4] or $n[2]>$n[5] or $n[3]>$n[7])
      then error("bad file counts") else {stage:$stage,group:$group,n:$n} end end] as $rows |
    if ($rows|length)!=8 or any(["observing","destroyed"][]; . as $stage |
        ([$rows[]|select(.stage==$stage)|.group] != ["hwui","dso","jar","dex"]))
      or any(range(0;4); . as $i | $rows[$i].n as $a | $rows[$i+4].n as $b |
        $a[0]!=$b[0] or any(range(0;9); $a[.]>$b[.]))
      or $rows[0].n[3]==0 or $rows[2].n[1]==0
    then error("incomplete visual session "+$session)
    else {session:$session,samples:($rows|map(.n as [$files,$opened,$read,$mapped,$opens,$reads,$bytes,$maps,$span] |
      del(.n)+{$files,$opened,$read,$mapped,$opens,$reads,$bytes,$maps,$span}))} end' "$dir/activity-probe.stderr"
done
