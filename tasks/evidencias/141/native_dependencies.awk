# llvm-readelf -d on both executables, manager additions and all session DSOs.
# Merge duplicate basenames conservatively. This is not a linker namespace model.
function visit(root, name,   i, libs, n) {
    if (visited[root,name]++) return
    if (!(name in known)) {
        print "missing input", name > "/dev/stderr"
        failed = 1
        return
    }
    n = split(edges[name],libs)
    for (i = 1; i <= n; ++i) visit(root,libs[i])
}
/^File: / {
    pieces = split($2,path,"/")
    file = path[pieces]
    if (file=="linker64") file="ld-android.so"
    known[file]++
}
/\(NEEDED\)/ {
    lib = $NF
    gsub(/[][]/,"",lib)
    edges[file] = edges[file] " " lib
}
END {
    visit("manager","servicemanager")
    visit("provider","apex-service")
    if (failed) exit 1
    for (file in known)
        printf "%s\t%d\t%d\t%d\n",file,known[file],(visited["manager",file]>0),(visited["provider",file]>0)
}
