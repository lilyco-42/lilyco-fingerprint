"""Linux integration smoke: isolated executables, real HTTP, detector and SQLite."""
from pathlib import Path
import tempfile, json, subprocess, time, socket
from urllib import request, error

root = Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory() as tmp:
    d = Path(tmp)
    (d/'data').mkdir()
    for f in ['shared_detector.bin','unified_bank.json']:
        (d/'data'/f).symlink_to(root/'data'/f)
    with socket.socket() as sock:
        sock.bind(('127.0.0.1',0))
        port = sock.getsockname()[1]
    (d/'settings.toml').write_text(f'port={port}\nbank="data"\nmax_bytes=16384\ntop=5\n')
    (d/'agents.toml').write_text('timeout_secs=1\ncache_bytes=1024\nretention=2\nmax_rounds=3\n')
    (d/'models_cache.json').write_text('{"models":[{"slug":"demo"}]}')
    for name in ['codex','claude']:
        script = 'test "$1" = exec || exit 1; exec >answer' if name=='codex' else 'test "$1" = --print || exit 1'
        (d/name).write_text('#!/bin/sh\n'+script+'\ni=0;while [ "$i" -lt 300 ]; do echo $(( (i*23)%355 + 1 )); i=$((i+1));done\n')
        (d/name).chmod(0o700)
    process = subprocess.Popen([root/'target/debug/server'],cwd=d,env={'PATH':tmp,'CODEX_HOME':tmp,'HOME':tmp})
    def call(path, body=None, expected=200, local=True):
        headers={'Content-Type':'application/json'}
        if local:
            headers['X-Lilyco']='local'
        req=request.Request(f'http://127.0.0.1:{port}/'+path,None if body is None else json.dumps(body).encode(),headers)
        try:
            with request.urlopen(req,timeout=4) as res:
                assert res.status==expected
                return json.load(res)
        except error.HTTPError as e:
            assert e.code==expected,(e.code,expected)
    try:
        for _ in range(100):
            try:
                cat=call('agents')
                break
            except error.URLError:
                time.sleep(.05)
        else:
            raise RuntimeError('startup')
        assert len(cat['choices'])==3
        call('agents',expected=403,local=False)
        call('probe',{'agent':'Codex','model':'unknown'},422)
        call('probe',{'agent':'Claude','extra':True},422)
        for choice in cat['choices']:
            row=call('probe',choice['target'])
            assert row['report']['numbers']==300 and row['saved']
        assert len(call('history'))==2
        from concurrent.futures import ThreadPoolExecutor
        (d/'claude').write_text('#!/bin/sh\nexec /bin/sleep 3\n')
        with ThreadPoolExecutor(1) as pool:
            slow=pool.submit(call,'probe',{'agent':'Claude'},504)
            for _ in range(50):
                if call('probe/status'):
                    break
                time.sleep(.01)
            else:
                raise RuntimeError('probe never busy')
            call('probe',{'agent':'Codex'},429)
            slow.result()
            assert call('probe/status') is False
        for command,code in [("echo 'flagged for possible cybersecurity risk' >&2; exit 1",403),("echo '401 Unauthorized' >&2; exit 1",401),("echo model_not_found >&2; exit 1",404),('exit 2',502),('exec /bin/sleep 3',504),('echo invalid',422)]:
            (d/'claude').write_text('#!/bin/sh\n'+command+'\n')
            call('probe',{'agent':'Claude'},code)
        assert [e['outcome'] for e in call('history')]==['E422','E504']
        print('agent smoke OK')
    finally:
        process.terminate()
        process.wait(timeout=3)
