#!/bin/sh
# Downloads the eight labelled LogHub samples of 2,000 lines into loghub/, which git ignores.
# Their licence does not allow passing them on: never commit them or quote lines from them.
set -eu
cd "$(dirname "$0")"
mkdir -p loghub
for name in Apache HDFS Hadoop Linux OpenSSH OpenStack Spark Zookeeper; do
    file="${name}_2k.log_structured.csv"
    if [ ! -s "loghub/$file" ]; then
        curl -fsSL --retry 3 -o "loghub/$file.part" \
            "https://raw.githubusercontent.com/logpai/loghub/master/$name/$file"
        mv "loghub/$file.part" "loghub/$file"
    fi
    echo "loghub/$file"
done
