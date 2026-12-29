"""Isolated, actual WebView2 and an offline trusted static engine."""
from pathlib import Path
import json,os,shutil,socket,sqlite3,subprocess,tempfile,sys,time
from contextlib import contextmanager
from urllib.request import urlopen
from playwright.sync_api import sync_playwright,expect

@contextmanager
def desktop(binary,profile,env,legacy=False):
    with socket.socket() as sock:
        sock.bind(('127.0.0.1',0));port=sock.getsockname()[1]
    address=f"http://127.0.0.1:{port}"
    opts=dict(env,WORKBENCH_DATA_DIR=str(profile),WEBVIEW2_USER_DATA_FOLDER=str(profile.parent/'browser'),
          WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=f"--remote-debugging-port={port} --remote-debugging-address=127.0.0.1")
    startup=subprocess.STARTUPINFO()
    startup.dwFlags|=subprocess.STARTF_USESHOWWINDOW
    startup.wShowWindow=0
    start=time.monotonic()
    process=subprocess.Popen([binary],env=opts,cwd=binary.parent,startupinfo=startup)
    try:
        for _ in range(120):
            assert process.poll() is None, process.returncode
            try:
                with urlopen(address+'/json/version',timeout=.5):break
            except OSError:time.sleep(.2)
        with sync_playwright() as pw:
            browser=pw.chromium.connect_over_cdp(address)
            page=browser.contexts[0].pages[0]
            page.set_default_timeout(12000)
            page.wait_for_selector('[aria-label="文章标题"]' if legacy else '[data-ready=true]')
            print("Windows WebView2 ready, elapsed including CDP",round(time.monotonic()-start,2),flush=True)
            errors=[]
            page.on('pageerror',lambda e:errors.append(str(e)))
            yield page
            assert not errors, errors
            browser.close()
    finally:
        process.terminate()
        process.wait(timeout=20)

def run(folder,output):
    base=Path(tempfile.mkdtemp(prefix='suseng-native-'))
    binary=base/'app/bin/windows/extracted/suseng.exe'
    binary.parent.mkdir(parents=True)
    for f in ['suseng.exe','WebView2Loader.dll']:
        if (folder/f).exists():shutil.copy2(folder/f,binary.parent/f)
    profile=base/'工作区'
    profile.mkdir()
    env={**os.environ,'GIT_ALLOW_PROTOCOL':'file','GIT_CONFIG_GLOBAL':'NUL','GIT_CONFIG_NOSYSTEM':'1','GIT_TERMINAL_PROMPT':'0'}
    engine=Path(env['WORKBENCH_UNIFIED_ENGINE'])
    def git(root,*args):
        return subprocess.check_output(['git','-c','core.autocrlf=false','-c','user.name=Fixture','-c','user.email=test@example.invalid',*args],cwd=root,env=env,stderr=subprocess.PIPE).strip()
    assert not git(engine,'remote')
    target=base/'site'
    git(base,'clone','--no-hardlinks',str(engine),str(target))
    git(target,'remote','remove','origin')
    output.mkdir(exist_ok=True,parents=True)
    dest=target/'content/published/posts/lighthouse.md'
    with desktop(binary,profile,env) as p:
        p.get_by_test_id('new').click()
        p.get_by_label('文章标题').fill('灯塔与海图')
        p.get_by_label('正文 Markdown').fill('A synthetic lighthouse.\n\n## Chart')
        p.locator('.meta summary').click()
        p.get_by_label('编号').fill('N-11')
        p.get_by_label('Slug').fill('lighthouse')
        p.get_by_label('摘要').fill('Synthetic editorial review')
        p.locator('.meta summary').click()
        expect(p.get_by_role('status')).to_have_text('已保存')
        p.get_by_text('返回日程',exact=False).click()
        p.get_by_text('灯塔与海图',exact=True).wait_for()
        p.screenshot(path=output/'desktop.png')
        p.evaluate("""path=>window.__TAURI_INTERNALS__.invoke('save_config',{id:'git-content',config:{repository_path:path,profile:'Unified Site',auto_push:'false',auto_commit:'false'},clearSecrets:[]})""",str(target))
    with desktop(binary,profile,env) as p:
        p.get_by_text('灯塔与海图',exact=True).click()
        expect(p.get_by_label('正文 Markdown')).to_have_value('A synthetic lighthouse.\n\n## Chart')
        p.get_by_text('出版审校',exact=True).click()
        p.get_by_text('构建站点预览',exact=True).click()
        p.locator(".proof pre, [role=alert]").first.wait_for(timeout=45000)
        if p.locator('[role=alert]').count():raise AssertionError(p.locator('[role=alert]').first.inner_text())
        assert not dest.exists()
        assert 'lighthouse' in p.locator('.proof pre').inner_text()
        assert 'A synthetic lighthouse' in p.frame_locator('iframe').locator('body').inner_text()
        publish=p.get_by_role('button',name='确认出版')
        expect(publish).to_be_disabled()
        p.locator('.proof input[type=checkbox]').check()
        publish.click()
        p.locator(".proof [role=status]:not(:empty), [role=alert]").first.wait_for(timeout=45000)
        if p.locator('[role=alert]').count():raise AssertionError(p.locator('[role=alert]').first.inner_text())
        expect(p.locator('.paneBar [role=status]')).to_have_text('已保存')
        assert 'A synthetic lighthouse' in dest.read_text(encoding='utf8')
        assert not git(target,'remote')
        print('Saved revision → restart → built preview → diff → explicit author grant → verified local file')
        p.get_by_label('正文 Markdown').fill('Changed only in the workbench')
        expect(p.locator('.paneBar [role=status]')).to_have_text('已保存')
        assert 'Changed only' not in dest.read_text(encoding='utf8')
        p.get_by_text('修订记录',exact=False).first.click()
        p.locator('.paper>details:last-of-type details summary').first.click()
        p.get_by_text('恢复此版正文',exact=False).first.click()
        expect(p.get_by_label('正文 Markdown')).to_have_value('A synthetic lighthouse.\n\n## Chart')
        expect(p.locator('.paneBar [role=status]')).to_have_text('已保存')
    db=sqlite3.connect(profile/'workbench.sqlite3')
    assert db.execute('pragma integrity_check').fetchone()[0]=='ok'
    assert db.execute("select count(*) from publish_jobs where status='success'").fetchone()[0]==1
    assert db.execute('select count(*) from remote_mappings').fetchone()[0]==1
    h=json.loads(db.execute('select header from edition_heads').fetchone()[0])
    assert h['publishedDate'] and h['status']=='published'
    date=h['publishedDate']
    assert date in dest.read_text(encoding='utf8')
    db.close()
    print('Revision restore preserved first publication date, original transaction and mapping')

if __name__=='__main__':run(Path(sys.argv[1]).resolve(),Path(sys.argv[2]))
