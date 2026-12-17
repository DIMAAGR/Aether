# jq -nce -f compare25.jq {installed,timings}25{r,f,g,h,i}.jsonl
def stats:
  sort as $v | ($v|length) as $n |
  {n:$n,min:$v[0],median:(( $v[(($n-1)/2|floor)] + $v[($n/2|floor)] ) / 2),
   p95:$v[(($n*0.95)|ceil)-1],max:$v[-1]};
def metrics:
  . as $rows |
  reduce ($rows[0]|keys[]) as $k ({}; .[$k]=($rows|map(.[$k])|stats));
def summary:
  {scan_ms,pm_ms,settings_ms,metal_ns,server_faults:.server.faults,server_ns:.server.monotonic_ns,
   server_disk_read:.server.disk_read,server_calls:.server.unix_calls,
   apk_calls:(.io.framework[0]+.io.apk[0]),apk_bytes:(.io.framework[1]+.io.apk[1]),
   apk_mapped:(.io.framework[3]+.io.apk[3]),parser_bytes:.io.parser[1],
   apk_parser_bytes:(.io.framework[1]+.io.apk[1]+.io.parser[1]),
   hash_cache_bytes:(.hashes|map(select(.stage=="cache"))|.[0].sha_bytes),
   cache_ns:(.hashes|map(select(.stage=="cache"))|.[0].wall_ns)};
[inputs|{source:input_filename,row:.}] as $all |
($all | map(select(.row.native==false)|.row)) as $timings |
$all | map(select(.row.phase=="launch")) | group_by(.source)|
map(map(.row)|.[-5:]|
  if map(.framework)!=[2,0,0,1,2] or any(.[];.phase!="launch" or
    (.framework==0 and .directories!=0) or (.framework!=0 and .directories!=4)
    or (.hashes|length)!=4 or .server.faults==null or .drain==null)
  then error("invalid or incomplete control block") else . end)|
flatten as $rows |
if ($rows|length)!=25 or ($rows|unique_by(.session)|length)!=25 then error("incomplete or repeated sessions") else . end |
$rows|map(. as $r|($timings|map(select(.session==$r.session))) as $t|
  if ($t|length)!=1 or $t[0].metal_ns<=0 or $t[0].reaped!=16 or $t[0].presentations<1
  then error("missing or invalid launch") else .+{metal_ns:$t[0].metal_ns} end)
| group_by(.framework)[]|{framework:.[0].framework,stats:(map(summary)|metrics)}
