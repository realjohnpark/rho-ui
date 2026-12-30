#!/bin/bash
# How often one UI test fails, alone and under load, as it is; with the page's list asked for before the session is saved; and with the fix (.github/fix.patch).
T=a_waiting_link_yields_to_someone_who_goes_on; F=crates/rho-ui/src/ui_tests/stale_lists.rs
build() { cargo test --locked --profile ci -p rho-ui --bin rho-ui --no-run --message-format=json 2>/tmp/build.err | python3 -c "
import sys,json
for l in sys.stdin:
    m=json.loads(l)
    if m.get('executable') and m['target']['name']=='rho-ui' and m['profile']['test']: print(m['executable'])" | tail -1; }
loop() { n=$1; runs=$2; par=$3; bin=$4; rm -rf /tmp/r; mkdir /tmp/r; seq $runs | (cd crates/rho-ui; xargs -P $par -I{} sh -c "timeout 300 $bin $T --exact --nocapture > /tmp/r/{} 2>&1; echo \$? > /tmp/r/{}.rc; :") 
  sed -i 's/^/ /' /dev/null; ok=$(cat /tmp/r/*.rc | grep -cx 0); echo "== $n: $((runs-ok)) of $runs failed, $par at once"; grep -hA3 'panicked at' /tmp/r/* | grep -vE '^--|note:|^thread' | sort | uniq -c | sort -rn | head -12; grep -h '^test result' /tmp/r/* | sed 's/finished.*//' | sort | uniq -c | head -3; }
bin=$(build); [ -n "$bin" ] || { tail -40 /tmp/build.err; exit 1; }
T=ui_tests::stale_lists::$T; cp $bin /tmp/asis; loop as-is-4 1000 4 /tmp/asis; loop as-is-16 2000 16 /tmp/asis
python3 - $F <<'P' || exit 1
import sys
p=sys.argv[1]; s=open(p).read(); a='''        ui.fake()
            .save_session("linked", Path::new("/w/plain"), "linked");
        let app = ui.app.clone();'''
assert s.count(a)==1
open(p,'w').write(s.replace(a,'''        if loads { ui.wait_for_daemon("the list asked for first", |fake| fake.waiting(Answers::SessionLists) != 0); }
'''+a))
P
bin=$(build); [ -n "$bin" ] || { tail -40 /tmp/build.err; exit 1; }; cp $bin /tmp/late; loop asked-first 40 4 /tmp/late
git checkout -q -- $F; git apply .github/fix.patch || exit 1
bin=$(build); [ -n "$bin" ] || { tail -40 /tmp/build.err; exit 1; }; cp $bin /tmp/fixed; loop fixed-4 1000 4 /tmp/fixed; loop fixed-16 2000 16 /tmp/fixed
