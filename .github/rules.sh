#!/bin/bash
# Tests as they are, then with one rule broken at a time.
bad=0
show() { grep -aA2 'panicked at' "$1" | cut -c1-300 | head -12; grep -aE '^test .*(FAILED|failed)|^test result: .*[1-9][0-9]* (passed|failed)|^error' "$1" | sort -u | head -20; }
run() { n=$1; shift; timeout 4000 "$@" > "/tmp/$n" 2>&1; rc=$?; echo "== $n rc=$rc"; show "/tmp/$n"; }
good() { run "$@"; [ $rc = 0 ] || { bad=1; tail -60 "/tmp/$1"; }; }
mut() {
  n=$1; f=$2
  python3 - "$f" "$3" "$4" <<'P' || { echo "== $n NOT APPLIED"; bad=1; return; }
import sys
p,a,b=sys.argv[1:]; s=open(p).read()
if s.count(a)!=1: sys.exit(1)
open(p,'w').write(s.replace(a,b))
P
  run "$n" $UI $NEW; git checkout -q -- crates
  grep -aqE '^test .* \.\.\. FAILED|^test result: FAILED' "/tmp/$n" || { echo "== $n: no test failed"; bad=1; tail -30 "/tmp/$n"; }
}
UI="cargo test --locked --profile ci --no-fail-fast -p rho-ui --bin rho-ui -- --test-threads 4"
good core cargo test --locked --profile ci --no-fail-fast -p rho-ui-core
mkdir -p /tmp/shots; good ui $UI
good clippy cargo clippy --locked --profile ci -p rho-ui-core -p rho-ui --all-targets -- -D warnings
good timing cargo xtask check-test-timing
good clippy-web cargo xtask clippy-web
D=crates/rho-ui-core/src/daemon.rs
UI="cargo test --locked --profile ci --no-fail-fast -p rho-ui-core --test daemon -- --test-threads 4"
NEW="a_first_page_shows_with list_follows_the_cursor"
mut each-page-shows-all-the-same $D 'if !has_top {' 'if true {'
mut the-first-page-shows-alone $D '        listing.sessions.extend(top);
' '        drop(top);
'
mut the-first-copy-wins $D '        listing.sessions.truncate(alone);
' '        let _ = alone;
'
mut an-older-rho-shows-one-page $D 'if !has_top {' 'if false {'
exit $bad
