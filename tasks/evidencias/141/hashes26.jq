# jq -nce -f hashes26.jq installed{25r,25f,25g,25h,25i,26j,26k,26l,26m,26n}.jsonl
def stats:
  sort as $v | ($v|length) as $n |
  {n:$n,min:$v[0],median:(($v[(($n-1)/2|floor)] + $v[($n/2|floor)])/2),
   p95:$v[(($n*0.95)|ceil)-1],max:$v[-1]};
def pair:
  .hashes|map(select(.stage=="system" or .stage=="cache"))|
  if (map(.stage)|sort)!=["cache","system"] or any(.[];.ok!=true)
  then error("missing stage") else . end;
# Same five observations per block as compare25.jq. Exclude only the extra opening in 25f.
[inputs|select(.session!="activity-caceebf53cec6439cd414a4e297c8397")|. + {build:(input_filename|capture("installed(?<build>25|26)[a-z].jsonl$").build)}] |
if length!=50 or (unique_by(.session)|length)!=50 then error("expected 50 unique launches") else . end |
group_by(.build,.framework)[] | . as $group |
{build:.[0].build,framework:.[0].framework,stats:(
  reduce ["objects","sha_bytes","read_calls","wall_ns","faults","disk_read","cpu_ticks"][] as $key
    ({}; .[$key]=($group|map(pair|map(.[$key])|add)|stats)))}
