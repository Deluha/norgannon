#!/bin/bash
# Records real logs from real programs, in a folder of your choice:
#
#     ./record.sh OUT [postgres redis replica php git pip]
#
# Nothing is deleted from these logs, so every line nor calls missing is a false report. That is
# known for no log found on the internet. Everything runs on this machine, side by side, in about
# a minute. It needs whichever of the programs you name; the servers listen on sockets or on
# 127.0.0.1 only, and are stopped at the end.
#
# The logs beside this script are kept as they are: name another folder. See SOURCES.md.
set -eu
out=$(mkdir -p "$1" && cd "$1" && pwd)
shift
[ $# -gt 0 ] || set -- postgres redis replica php git pip
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

# A small shop: orders lock a row, take from the stock and commit. A new connection for each one.
postgres() {
    local bin data=$PWD/data
    bin=$(ls -d /usr/lib/postgresql/*/bin | tail -1)
    # The server refuses to run as root, so it gets another number inside a namespace of its own.
    local as=()
    [ "$(id -u)" != 0 ] || as=(unshare --map-user=1000 --map-group=1000)
    "${as[@]}" "$bin/initdb" -D "$data" -U shop --no-sync -A trust >/dev/null
    cat >>"$data/postgresql.conf" <<CONF
listen_addresses = ''
unix_socket_directories = '$PWD'
log_connections = on
log_disconnections = on
log_checkpoints = on
log_min_duration_statement = 0
checkpoint_timeout = 30s
autovacuum = off
log_timezone = 'UTC'
fsync = off
CONF
    "${as[@]}" "$bin/pg_ctl" -D "$data" -l "$out/postgres.log" -w start >/dev/null
    export PGHOST=$PWD PGUSER=shop PGDATABASE=postgres
    "$bin/psql" -q -c "create table orders(id serial primary key, item int, qty int);
        create table stock(item int primary key, n int check (n >= 0));
        insert into stock select i, 40 from generate_series(1, 50) i"
    printf '%s\n' '\set item random(1, 50)' '\set qty random(1, 3)' 'BEGIN;' \
        'SELECT n FROM stock WHERE item = :item FOR UPDATE;' \
        'UPDATE stock SET n = n - :qty WHERE item = :item;' \
        'INSERT INTO orders(item, qty) VALUES (:item, :qty);' 'COMMIT;' >order.sql
    printf '%s\n' '\set item random(1, 50)' 'SELECT count(*) FROM orders WHERE item = :item;' \
        'SELECT n FROM stock WHERE item = :item;' >browse.sql
    echo 'UPDATE stock SET n = 40 WHERE n < 5;' >refill.sql
    "$bin/pgbench" -n -C -c 4 -j 1 -T 48 -R 6 \
        -f order.sql@5 -f browse.sql@4 -f refill.sql@1 >/dev/null 2>&1 || true
    "${as[@]}" "$bin/pg_ctl" -D "$data" -m fast -w stop >/dev/null
}

# Clients come and go while the server saves to disk every two seconds.
redis() {
    redis-server --port 0 --unixsocket "$PWD/redis.sock" --dir "$PWD" --save "2 3" \
        --loglevel verbose --logfile "$out/redis.log" &
    local server=$! end=$((SECONDS + 48)) i=0
    sleep 0.5
    while [ $SECONDS -lt $end ]; do
        redis-cli -s redis.sock incr visits
        redis-cli -s redis.sock get k$((RANDOM % 900))
        sleep 0.$((RANDOM % 7 + 2))
    done >/dev/null &
    while [ $SECONDS -lt $end ]; do
        redis-cli -s redis.sock set k$((RANDOM % 900)) $((i += 1))
        sleep 0.$((RANDOM % 5 + 1))
    done >/dev/null
    wait $!
    redis-cli -s redis.sock shutdown nosave
    wait $server
}

# A second server copies a first one that keeps going away.
replica() {
    mkdir first second
    redis-server --port 16400 --bind 127.0.0.1 --dir second --save "" --loglevel verbose \
        --logfile "$out/replica.log" --replicaof 127.0.0.1 16399 &
    local second=$! first i
    for i in $(seq 16); do
        redis-server --port 16399 --bind 127.0.0.1 --dir first --save "" --logfile /dev/null &
        first=$!
        sleep 2.$((RANDOM % 9))
        redis-cli -p 16399 set "k$i" "$i" >/dev/null
        sleep 0.3
        kill $first && wait $first || true
        sleep 0.$((RANDOM % 6 + 1))
    done
    kill $second && wait $second || true
}

# Three visitors at a time, three workers, now and then a page that is not there.
php() {
    mkdir site
    echo '<?php usleep(rand(500, 30000)); if (rand(0, 20) == 0) http_response_code(404);' \
        >site/index.php
    touch site/a.css site/b.css
    PHP_CLI_SERVER_WORKERS=3 command php -S 127.0.0.1:18077 -t site 2>"$out/php.log" &
    local server=$!
    sleep 0.7
    for _ in $(seq 420); do
        case $((RANDOM % 5)) in
            0) echo a.css ;;
            1) echo b.css ;;
            *) echo "index.php?n=$((RANDOM % 50))" ;;
        esac
    done | xargs -P 3 -I{} sh -c \
        'curl -s -o /dev/null "http://127.0.0.1:18077/{}"; sleep 0.0$(($$ % 9 + 1))'
    kill $server && wait $server || true
}

# Forty-five rounds of ordinary work in a small repository, as git's own trace.
git() {
    mkdir repo && cd repo
    export GIT_TRACE2=$out/git.log GIT_CONFIG_GLOBAL=/dev/null
    export GIT_AUTHOR_NAME=a GIT_AUTHOR_EMAIL=a@example.com
    export GIT_COMMITTER_NAME=a GIT_COMMITTER_EMAIL=a@example.com
    rm -f "$GIT_TRACE2"
    command git init -q .
    local i
    for i in $(seq 45); do
        echo $RANDOM >"f$((RANDOM % 9))"
        command git status -s >/dev/null
        command git add -A
        command git commit -qm "change $i" || true
        [ $((i % 4)) != 0 ] || command git log --oneline -3 >/dev/null
        [ $((i % 7)) != 0 ] || { command git branch "b$i" && command git diff HEAD~1 >/dev/null; }
        [ $((i % 20)) != 0 ] || command git gc -q
    done
}

# Downloads a few packages and all they need. Different every time, so its log is not kept here.
pip() {
    python3 -m pip download -q --no-cache-dir -d packages --log "$out/pip.log" \
        flask requests rich httpx pytest black >/dev/null 2>&1
}

for name in "$@"; do
    (mkdir "$scratch/$name" && cd "$scratch/$name" && "$name") &
done
wait
wc -l "$out"/*.log
