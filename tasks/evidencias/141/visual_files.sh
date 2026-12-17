#!/bin/sh
set -eu
for dir do
  jq -RncMe --arg session "$(basename "$dir")" '
    [inputs|select(startswith("visual-"))|split(" ")] as $rows |
    [$rows[]|select(.[0]=="visual-jars")|{stage:.[1],first:(.[2]|tonumber),repeats:(.[3]|tonumber),first_ns:(.[4]|tonumber),repeat_ns:(.[5]|tonumber)}] as $jars |
    [$rows[]|select(.[0]=="visual-idle-dso")|.[1]] as $idle |
    if ($jars|map(.stage))!=["observing","destroyed"] or any($jars[];.first!=34 or .repeats!=34 or .first_ns<=0 or .repeat_ns<=0)
       or ($idle|length)!=1 or ($idle[0]|test("^[a-f0-9]{64}$")|not)
       or any(["observing","destroyed"][]; . as $stage |
            [$rows[]|select(.[0]=="visual-io" and .[1]==$stage)|.[2:7]] !=
            [["hwui","195","195","195","195"],["dso","74","73","73","73"],["jar","34","34","34","34"],["dex","1","1","1","1"]])
    then error("unexpected access counts "+$session) else {session:$session,jars:$jars,idle:$idle[0]} end' "$dir/activity-probe.stderr"
done
