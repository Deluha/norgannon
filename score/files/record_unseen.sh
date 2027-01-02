#!/bin/bash
# Records the logs of the unseen test (docs/scoreboard.md, section 7) from real programs:
#
#     sudo ./record_unseen.sh OUT [haproxy rabbitmq unbound dovecot supervisor rclone ansible]
#
# Nothing is deleted from these logs, cut, filtered, sorted or changed afterwards. They begin when
# the program starts and end when it has stopped. So every line nor calls missing is a false report.
#
# It needs root, for namespaces only. All programs run in a world of their own: a network without
# any way out, a machine called `shop` with a user called `shop`, and an empty /srv in memory that
# is gone at the end. No service of the machine is used. It takes about a minute.
#
# On Ubuntu 24.04: apt-get install haproxy rsyslog rabbitmq-server unbound dovecot-imapd
# dovecot-lmtpd rclone, without starting their services, and, in a Python environment that is
# first on the PATH: pip install supervisor ansible-core pika
#
# The logs beside this script are kept as they are: name another folder. See SOURCES.md.
set -eu
if [ "${INSIDE:-}" != yes ]; then
    out=$(mkdir -p "$1" && cd "$1" && pwd)
    shift
    exec env -i INSIDE=yes PATH="$PATH:/usr/sbin" LANG=C.UTF-8 TZ=UTC \
        unshare --mount --uts --net --ipc --pid --fork --mount-proc \
        bash "$(realpath "$0")" "$out" "$@"
fi
keep=$1
shift
[ $# -gt 0 ] || set -- haproxy rabbitmq unbound dovecot supervisor rclone ansible

hostname shop
ip link set lo up
# The names of the machine and of its users must not get into a log.
sed 's/^root:[^:]*:0:0:.*/shop:x:0:0:shop:\/srv\/shop:\/bin\/bash/' /etc/passwd >/tmp/passwd.$$
mount -t tmpfs none /srv
out=/srv/shop/logs
mkdir -p $out
mv /tmp/passwd.$$ /srv/passwd
echo '127.0.0.1 localhost shop' >/srv/hosts
chmod 644 /srv/passwd /srv/hosts
mount --bind /srv/passwd /etc/passwd
mount --bind /srv/hosts /etc/hosts
export HOME=/srv/shop USER=shop LOGNAME=shop

nap() { sleep "0.$((RANDOM % $1 + 1))"; }

# Waits until something listens there.
listens() {
    local i
    for i in $(seq 300); do
        (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null && return
        sleep 0.1
    done
    echo "nothing listens on port $1" >&2
    return 1
}

# A web shop behind HAProxy: two servers for the pages and one for the pictures. Three visitors at
# a time. One of the servers goes away now and then. HAProxy has no log file of its own, so
# rsyslog writes it, as it does on Ubuntu, but this one listens for HAProxy only.
haproxy() {
    cat >rsyslog.conf <<CONF
module(load="imuxsock" SysSock.Use="off")
input(type="imuxsock" Socket="$PWD/log.sock" RateLimit.Interval="0" UseSysTimeStamp="off")
*.* action(type="omfile" file="$out/haproxy.log")
CONF
    rsyslogd -n -f "$PWD/rsyslog.conf" -i "$PWD/rsyslog.pid" &
    local syslog=$!
    until [ -S log.sock ]; do sleep 0.1; done
    cat >server.py <<'PY'
import random, sys, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

class Shop(BaseHTTPRequestHandler):
    def answer(self):
        self.rfile.read(int(self.headers.get("Content-Length", 0)))
        slow = 2 if self.path == "/report" else 0.06
        time.sleep(random.random() * slow)
        code = 404 if "old" in self.path else 303 if self.command == "POST" else 200
        if random.random() < 0.01:
            code = 500
        body = b"x" * random.randint(200, 4000)
        self.send_response(code)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)
    do_GET = do_POST = answer
    def log_message(self, *args): pass

ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), Shop).serve_forever()
PY
    cat >haproxy.cfg <<CONF
global
    log $PWD/log.sock local0 debug
    stats socket $PWD/admin.sock
defaults
    mode http
    log global
    option httplog
    timeout connect 1s
    timeout client 5s
    timeout server 1s
    retries 1
    option redispatch
frontend web
    bind 127.0.0.1:18080
    acl picture path_beg /img/
    use_backend pictures if picture
    default_backend pages
backend pages
    balance roundrobin
    option httpchk GET /health
    server page1 127.0.0.1:18081 check inter 500 fall 2 rise 2
    server page2 127.0.0.1:18082 check inter 500 fall 2 rise 2
backend pictures
    server pic1 127.0.0.1:18083 check inter 1s
CONF
    python3 server.py 18081 2>/dev/null & local one=$!
    python3 server.py 18082 2>/dev/null & local two=$!
    python3 server.py 18083 2>/dev/null & local three=$!
    listens 18081 && listens 18082 && listens 18083
    command haproxy -W -f haproxy.cfg -p haproxy.pid >/dev/null 2>&1 &
    local proxy=$!
    listens 18080
    local end=$((SECONDS + 48)) who
    for who in 1 2 3; do
        (
            web() { curl -s -o /dev/null "$@" || true; }
            shop=http://127.0.0.1:18080
            while [ $SECONDS -lt $end ]; do
                item=$((RANDOM % 60))
                web $shop/
                web $shop/img/logo.png
                web "$shop/item?id=$item"
                web "$shop/img/$item.jpg"
                [ $((RANDOM % 3)) != 0 ] || {
                    web -d "id=$item&n=$((RANDOM % 4 + 1))" $shop/cart
                    nap 4
                    web $shop/checkout
                    [ $((RANDOM % 4)) = 0 ] || web -d pay=yes $shop/order
                }
                [ $((RANDOM % 15)) != 0 ] || web "$shop/old/$item"
                [ $((RANDOM % 25)) != 0 ] || web -m 0.2 $shop/report # does not wait
                nap 9
            done
        ) &
        pids[who]=$!
    done
    local i
    for i in 1 2 3; do
        sleep 9
        kill $two && wait $two || true
        sleep 4
        python3 server.py 18082 2>/dev/null & two=$!
    done
    wait "${pids[@]}"
    python3 -c 'import socket, sys
s = socket.socket(socket.AF_UNIX); s.connect("admin.sock"); s.sendall(b"show info\n")
print("haproxy", [l for l in s.makefile() if "DroppedLogs" in l])'
    kill -USR1 $proxy && wait $proxy || true
    kill $one $two $three
    sleep 0.5
    kill $syslog && wait $syslog || true
}

# Orders go through a queue. Shops send them, two packers fetch them. Some clients break off,
# and some have a wrong password.
rabbitmq() {
    mkdir db logs
    export RABBITMQ_NODENAME=rabbit@localhost RABBITMQ_MNESIA_BASE=$PWD/db \
        RABBITMQ_LOG_BASE=$PWD/logs RABBITMQ_LOGS=$out/rabbitmq.log \
        RABBITMQ_NODE_IP_ADDRESS=127.0.0.1 RABBITMQ_NODE_PORT=15673 \
        RABBITMQ_ENABLED_PLUGINS_FILE=$PWD/plugins RABBITMQ_CONFIG_FILE=$PWD/rabbitmq \
        RABBITMQ_PID_FILE=$PWD/rabbitmq.pid
    echo '[].' >plugins
    echo 'default_user = shop
default_pass = shop' >rabbitmq.conf
    local bin=/usr/lib/rabbitmq/bin
    $bin/rabbitmq-server >/dev/null 2>&1 &
    local server=$!
    listens 15673
    cat >client.py <<'PY'
import os, random, sys, time
import pika

end = time.monotonic() + 40
def connect(name, password="shop", host="/"):
    return pika.BlockingConnection(pika.ConnectionParameters(
        "127.0.0.1", 15673, host, pika.PlainCredentials("shop", password),
        client_properties={"connection_name": name}))

def shop(number):
    while time.monotonic() < end:
        kind = random.random()
        try:
            if kind < 0.06:
                connect(f"till-{number}", "shoq")
            elif kind < 0.09:
                connect(f"till-{number}", host="store")
            else:
                link = connect(f"till-{number}")
                channel = link.channel()
                channel.queue_declare("orders", durable=True)
                for _ in range(random.randint(1, 5)):
                    channel.basic_publish("", "orders", b"order %d" % random.randint(1, 999))
                    time.sleep(random.random() * 0.1)
                if kind < 0.13:
                    channel.queue_declare("orders", durable=False)  # not as it was declared
                if kind < 0.2:
                    link._impl._transport.abort()  # breaks off
                else:
                    link.close()
        except pika.exceptions.AMQPError:
            pass
        time.sleep(random.random() * 0.6)

def packer(number):
    while time.monotonic() < end:
        link = connect(f"packer-{number}")
        channel = link.channel()
        channel.queue_declare("orders", durable=True)
        for method, _, _ in channel.consume("orders", inactivity_timeout=0.3):
            if method:
                channel.basic_ack(method.delivery_tag)
            if random.random() < 0.04 or time.monotonic() > end:
                break
        link.close()

for number in (1, 2, 3):
    if os.fork() == 0:
        shop(number)
        os._exit(0)
for number in (1, 2):
    if os.fork() == 0:
        packer(number)
        os._exit(0)
for _ in range(5):
    os.wait()
PY
    python3 client.py 2>/dev/null
    $bin/rabbitmqctl stop rabbitmq.pid >/dev/null 2>&1
    wait $server || true
}

# A name server that asks a second one about the shop's names, and a third one that is away half
# of the time. Names come again, some do not exist.
unbound() {
    local i
    {
        echo "server:
    interface: 127.0.0.1@15354
    do-daemonize: no
    use-syslog: no
    logfile: /dev/null
    username: ''
    chroot: ''
    directory: $PWD
    pidfile: ''
    local-zone: shop.example. static"
        for i in $(seq 60); do
            echo "    local-data: 'item$i.shop.example. 20 A 10.4.1.$i'"
        done
        for i in www mail till depot; do
            echo "    local-data: '$i.shop.example. 5 A 10.4.2.${#i}'"
        done
        echo "    local-data: 'shop.example. 60 MX 10 mail.shop.example.'"
    } >second.conf
    sed "s/@15354/@15355/; s/shop\.example/post.example/g" second.conf >third.conf
    cat >first.conf <<CONF
server:
    interface: 127.0.0.1@15353
    access-control: 127.0.0.0/8 allow
    do-not-query-localhost: no
    do-daemonize: no
    use-syslog: no
    logfile: $out/unbound.log
    username: ''
    chroot: ''
    directory: $PWD
    pidfile: ''
    num-threads: 1
    module-config: iterator
    verbosity: 2
    log-queries: yes
    log-replies: yes
    infra-host-ttl: 3
forward-zone:
    name: shop.example.
    forward-addr: 127.0.0.1@15354
forward-zone:
    name: post.example.
    forward-addr: 127.0.0.1@15355
forward-zone:
    name: .
    forward-addr: 127.0.0.1@15354
CONF
    cat >ask.py <<'PY'
import os, random, socket, struct, time

end = time.monotonic() + 46
def ask(name, kind):
    head = struct.pack(">6H", random.randint(1, 65535), 0x0100, 1, 0, 0, 0)
    body = b"".join(bytes([len(p)]) + p.encode() for p in name.split(".")) + b"\0"
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
        s.settimeout(1)
        s.sendto(head + body + struct.pack(">2H", kind, 1), ("127.0.0.1", 15353))
        try:
            s.recv(4096)
        except TimeoutError:
            pass  # goes away without an answer

for _ in range(3):
    if os.fork() == 0:
        random.seed()
        while time.monotonic() < end:
            dice = random.random()
            zone = "post.example" if random.random() < 0.15 else "shop.example"
            if dice < 0.45:
                ask(f"{random.choice(['www', 'mail', 'till', 'depot'])}.{zone}", 1)
            elif dice < 0.8:
                ask(f"item{random.randint(1, 60)}.{zone}", 1)
            elif dice < 0.9:
                ask(zone, 15)
            elif dice < 0.97:
                ask(f"old{random.randint(1, 9)}.{zone}", 1)
            else:
                ask("nowhere.example", 1)
            time.sleep(random.random() * 1.6)
        os._exit(0)
for _ in range(3):
    os.wait()
PY
    command unbound -d -c second.conf 2>/dev/null & local second=$!
    command unbound -d -c third.conf 2>/dev/null & local third=$!
    sleep 0.5
    command unbound -d -c first.conf 2>/dev/null & local first=$!
    sleep 0.5
    python3 ask.py &
    local asking=$!
    for i in 1 2; do
        sleep 12
        kill $third && wait $third || true
        sleep 7
        command unbound -d -c third.conf 2>/dev/null & third=$!
    done
    wait $asking
    kill $first && wait $first || true
    kill $second $third
}

# Six people read their mail, and new mail comes in. One of them often mistypes the password, and
# sometimes a connection breaks.
dovecot() {
    mkdir run state mail
    chown 1000:1000 mail
    local who
    for who in anna ben carla david emma finn; do echo "$who:{PLAIN}$who-123"; done >users
    chmod 644 users
    cat >dovecot.conf <<CONF
base_dir = $PWD/run
state_dir = $PWD/state
log_path = $out/dovecot.log
protocols = imap lmtp
listen = 127.0.0.1
ssl = no
disable_plaintext_auth = no
auth_verbose = yes
auth_username_format = %Ln
mail_location = maildir:$PWD/mail/%u
mail_plugins = mail_log notify
plugin {
  mail_log_events = delete undelete expunge copy save mailbox_create mailbox_delete flag_change
  mail_log_fields = uid box msgid size
}
passdb {
  driver = passwd-file
  args = $PWD/users
}
userdb {
  driver = static
  args = uid=1000 gid=1000 home=$PWD/mail/%u
}
namespace inbox {
  inbox = yes
}
service imap-login {
  inet_listener imap {
    port = 15143
  }
}
service lmtp {
  inet_listener lmtp {
    port = 15024
  }
}
CONF
    command dovecot -F -c dovecot.conf >/dev/null 2>&1 &
    local server=$!
    listens 15143 && listens 15024
    cat >people.py <<'PY'
import imaplib, os, random, smtplib, socket, time

people = ["anna", "ben", "carla", "david", "emma", "finn"]
end = time.monotonic() + 46
def reader(who):
    while time.monotonic() < end:
        time.sleep(random.random() * 2.5)
        box = imaplib.IMAP4("127.0.0.1", 15143)
        try:
            wrong = random.random() < (0.3 if who == "ben" else 0.03)
            box.login(who, "oops" if wrong else who + "-123")
        except imaplib.IMAP4.error:
            box.shutdown()
            continue
        box.select("INBOX")
        found = box.search(None, "UNSEEN")[1][0].split()
        for number in found[:4]:
            box.fetch(number, "(RFC822)")
            time.sleep(random.random() * 0.1)
            if random.random() < 0.3:
                if random.random() < 0.5:
                    box.create("Kept")
                    box.copy(number, "Kept")
                box.store(number, "+FLAGS", "\\Deleted")
        if random.random() < 0.08:
            box.shutdown()  # the connection breaks
            continue
        box.expunge()
        if random.random() < 0.8:
            box.close()
        box.logout()

def post():
    number = 0
    while time.monotonic() < end:
        number += 1
        who = random.choice(people)
        if random.random() < 0.05:
            who = "nobody"
        try:
            with smtplib.LMTP("127.0.0.1", 15024, "shop") as link:
                link.sendmail("orders@example.com", [who + "@example.com"],
                    f"Message-ID: <{number}@example.com>\r\nFrom: orders@example.com\r\n"
                    f"To: {who}@example.com\r\nSubject: order {random.randint(100, 999)}\r\n\r\n"
                    + "thank you\r\n" * random.randint(1, 30))
        except smtplib.SMTPException:
            pass
        time.sleep(random.random() * 0.7)

for job in [post] + [lambda who=who: reader(who) for who in people]:
    if os.fork() == 0:
        random.seed()
        job()
        os._exit(0)
for _ in range(7):
    os.wait()
PY
    python3 people.py 2>/dev/null
    sleep 0.5
    kill $server && wait $server || true
}

# Supervisor looks after the shop's programs: some run for long, some crash and come back, one
# cannot start at all, and a clock starts short jobs every few seconds.
supervisor() {
    cat >work.sh <<'SH'
#!/bin/bash
# work.sh SECONDS PERCENT: works for up to so long, then fails that often.
sleep "$((RANDOM % $1)).$((RANDOM % 10))"
[ $((RANDOM % 100)) -ge "$2" ]
SH
    chmod +x work.sh
    {
        echo "[supervisord]
logfile = $out/supervisor.log
pidfile = $PWD/supervisord.pid
childlogdir = $PWD
[unix_http_server]
file = $PWD/supervisor.sock
[rpcinterface:supervisor]
supervisor.rpcinterface_factory = supervisor.rpcinterface:make_main_rpcinterface
[supervisorctl]
serverurl = unix://$PWD/supervisor.sock
[program:web]
command = sleep 1000
[program:till]
command = $PWD/work.sh 9 50
process_name = till-%(process_num)d
numprocs = 4
autorestart = true
[program:mailer]
command = $PWD/work.sh 5 90
startsecs = 2
autorestart = unexpected
startretries = 9
[program:printer]
command = bash -c 'sleep 0.2; exit 3'
startretries = 3"
        local job
        for job in invoices stock report; do
            echo "[program:$job]
command = $PWD/work.sh 3 15
autostart = false
autorestart = false
startsecs = 0"
        done
    } >supervisord.conf
    supervisord -n -c supervisord.conf >/dev/null 2>&1 &
    local server=$! end=$((SECONDS + 48)) i=0
    until [ -S supervisor.sock ]; do sleep 0.1; done
    sleep 1
    ctl() { supervisorctl -c supervisord.conf "$@" >/dev/null 2>&1 || true; }
    while [ $SECONDS -lt $end ]; do
        i=$((i + 1))
        ctl start stock
        [ $((i % 2)) != 0 ] || ctl start invoices
        [ $((i % 5)) != 0 ] || ctl start report
        [ $((i % 9)) != 0 ] || ctl restart web
        [ $((i % 11)) != 0 ] || ctl start printer
        nap 9
    done
    kill $server && wait $server || true
}

# Fourteen backups of a folder in which files come, change, move and go. What is replaced goes
# into a folder of its own. Once in a while the disk with the originals is not there.
rclone() {
    mkdir files backup
    local i n
    for n in $(seq 24); do head -c $((RANDOM + 100)) /dev/urandom >"files/photo$n.jpg"; done
    mkdir files/orders
    for i in $(seq 14); do
        for n in $(seq $((RANDOM % 5 + 1))); do
            head -c $((RANDOM + 100)) /dev/urandom >"files/photo$((RANDOM % 40 + 1)).jpg"
            echo "order $RANDOM" >"files/orders/$((RANDOM % 500)).txt"
        done
        [ $((i % 3)) != 0 ] || find files/orders -name '*.txt' | sort -R | head -1 | xargs -r rm
        [ $((i % 7)) != 0 ] || mv files/orders/"$(ls files/orders | head -1)" "files/kept$i.txt"
        [ $((i % 9)) != 0 ] || ln -sf nowhere "files/link$i"
        [ $((i % 6)) != 0 ] || mv files away
        command rclone sync files backup/now --backup-dir "backup/old$i" --track-renames \
            -vv --stats-one-line --log-file "$out/rclone.log" || true
        [ $((i % 6)) != 0 ] || mv away files
        sleep 2.$((RANDOM % 9))
    done
}

# Ten rounds over the shop's five tills and its depot: files are written and old lists cleared
# away. Some tills are closed and skip a step, and their printers often need a second try. After a
# task that fails for good, ansible quotes its source in lines without a time, so none does here.
ansible() {
    mkdir hosts
    cat >inventory <<CONF
[tills]
till1
till2
till3
till4
till5
[depot]
depot1
[all:vars]
ansible_connection=local
ansible_python_interpreter=$(command -v python3)
root=$PWD/hosts/{{ inventory_hostname }}
CONF
    cat >ansible.cfg <<CONF
[defaults]
inventory = $PWD/inventory
log_path = $out/ansible.log
local_tmp = $PWD/tmp
remote_tmp = $PWD/tmp
retry_files_enabled = False
CONF
    echo 'till {{ inventory_hostname }} round {{ round }} price {{ 90 | random }}' >price.j2
    cat >shop.yml <<'YML'
- name: Set up the tills
  hosts: tills
  gather_facts: false
  tasks:
    - name: Ask the till for its state
      ansible.builtin.command: "echo {{ ['open', 'open', 'closed'] | random }}"
      changed_when: false
      register: till
    - name: Make the folders
      ansible.builtin.file:
        path: "{{ root }}/{{ item }}"
        state: directory
      loop: [prices, receipts]
    - name: Write the prices
      ansible.builtin.template:
        src: price.j2
        dest: "{{ root }}/prices/today"
      when: 3 | random > 0
      notify: Load the prices
    - name: Write a receipt
      ansible.builtin.copy:
        content: "{{ 999 | random }}"
        dest: "{{ root }}/receipts/{{ 9 | random }}"
    - name: Print a test page
      ansible.builtin.command: bash -c '[ $((RANDOM % 3)) != 0 ]'
      changed_when: false
      when: till.stdout == 'open'
      register: page
      until: page.rc == 0
      retries: 9
      delay: 0
  handlers:
    - name: Load the prices
      ansible.builtin.command: "true"
- name: Look after the depot
  hosts: depot
  gather_facts: false
  tasks:
    - name: Make the folder
      ansible.builtin.file:
        path: "{{ root }}"
        state: directory
    - name: Count the boxes
      ansible.builtin.shell: "echo {{ 400 | random }} > {{ root }}/boxes"
    - name: Clear old lists
      ansible.builtin.file:
        path: "{{ root }}/list{{ 3 | random }}"
        state: absent
    - name: Write the new list
      ansible.builtin.copy:
        content: "{{ round }}"
        dest: "{{ root }}/list{{ round | int % 3 }}"
YML
    local i end=$((SECONDS + 45))
    for i in $(seq 10); do
        [ $SECONDS -lt $end ] || break
        ansible-playbook shop.yml -e "round=$i" </dev/null >/dev/null 2>&1 || true
        nap 9
    done
}

for name in "$@"; do
    (mkdir "/srv/shop/$name" && cd "/srv/shop/$name" && "$name") &
done
wait
cp "$out"/*.log "$keep"
wc -l "$keep"/*.log
