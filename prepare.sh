set -eu
mkdir -p data
npm install --ignore-scripts --prefix data lmfpd-data@0.0.1797620023779
cd data
base=node_modules/lmfpd-data
cat "$base"/chunks/shared_detector.bin.615713c4b480d8a0.[01].zst | zstd -d > detector.tmp
echo 'fcb574e118f6ed1a5d60594284125d9fa9c69ff1dc286b7b94fd7bf162646fd2  detector.tmp' | sha256sum -c -
mv detector.tmp shared_detector.bin
cp "$base/bundle.json" unified_bank.json
