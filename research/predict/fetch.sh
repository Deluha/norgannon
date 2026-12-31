#!/bin/sh
# Downloads two labelled LogHub logs, about 550 MB, into data/. For research use only: never commit them.
# They come from a copy on Hugging Face, because Zenodo refused the originals (HTTP 429) on 31 December 2026.
# Needs: pip install pyarrow
set -e
cd "$(dirname "$0")"
mkdir -p data
base=https://huggingface.co/datasets/logfit-project
for i in 0 1; do
    curl -sSfL -o data/bgl$i.parquet "$base/BGL/resolve/main/data/train-0000$i-of-00002.parquet" &
done
for i in 0 1 2 3 4; do
    curl -sSfL -o data/hdfs$i.parquet "$base/HDFS_v1/resolve/main/data/train-0000$i-of-00005.parquet" &
done
wait
sha256sum -c SHA256SUMS
