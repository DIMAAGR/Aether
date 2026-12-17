#!/bin/sh
# Process-local verification, before any guest work. One row per consumer.
set -eu
for dir do
    native=false
    if grep -q '^shell reply handle=' "$dir/installer.stderr" && ! grep -q '^artifact-io ' "$dir/installer.stderr"; then
        native=true
    fi
    for role in manager provider managed activity-probe installer; do
        log=$dir/$role.stderr
        case $role in
            manager|provider|managed) test -f "$log" ;;
            *) test -f "$log" || continue ;;
        esac
        jq -RncMe --argjson native "$native" --arg role "$role" --arg session "$(basename "$dir")" '
            [inputs|select(startswith("artifact-io "))|split(" ")|
              if length!=8 then error("bad record") else
              {group:.[1],bytes:(.[2]|tonumber),reads:(.[3]|tonumber),
               largest:(.[4]|tonumber),cpu_ns:(.[5]|tonumber),faults:(.[6]|tonumber),wall_ns:(.[7]|tonumber)}
              end] as $rows |
            (if $role=="provider" or $role=="managed" then
              [42332160,23763013,24535612,22611451,6708269] else [] end) as $apex |
            if ([$rows[]|select(.group=="Apex")|.bytes]!=$apex)
              or any($rows[]; .largest>65536 or .largest<1 or .faults<0 or .wall_ns<=0
                or .reads<((.bytes/65536|ceil)+1) or (.group!="Library" and .group!="Apex" and .group!="Classpath" and .group!="Apk"))
              or ($role=="activity-probe" and (([$rows[]|select(.group=="Apk")]|length)!=1 or all($rows[];.group!="Library") or all($rows[];.group!="Classpath")))
              or ($role=="installer" and ($native|not) and all($rows[];.group!="Classpath"))
              or ($role=="managed" and (all($rows[];.group!="Classpath") or all($rows[];.group!="Library")))
              or ($role=="manager" and ([$rows[].group]!=["Library","Library"]))
            then error("incomplete verification for "+$session+" "+$role) else
            {session:$session,role:$role,groups:($rows|group_by(.group)|map(
              {group:.[0].group,objects:length,bytes:map(.bytes)|add,reads:map(.reads)|add,
               largest:map(.largest)|max,cpu_ns:map(.cpu_ns)|add,faults:map(.faults)|add,
               wall_ns:map(.wall_ns)|add}))} end' "$log"
    done
done
