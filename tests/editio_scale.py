"""Cold and populated IndexedDB scenarios. Run against production UI."""
import sys,json
from pathlib import Path
from benchmark import serve,measure
from playwright.sync_api import expect,sync_playwright

with sync_playwright() as pw:
    url=serve(Path(sys.argv[1]))
    browser=pw.chromium.launch()
    p=browser.new_page(locale="en-GB",timezone_id="Pacific/Auckland")
    p.goto(url)
    p.wait_for_selector('[data-ready=true]')
    p.get_by_test_id("new").click()
    p.get_by_label('文章标题').fill('Original')
    expect(p.get_by_role('status')).to_have_text('已保存')
    p.get_by_text("返回日程",exact=False).click()
    data={}
    for size in [1000,10000]:
        p.evaluate("""async size=>{
        const db=await new Promise(resolve=>{const q=indexedDB.open('suseng');q.onsuccess=()=>resolve(q.result)})
        await new Promise((resolve,reject)=>{
          const tx=db.transaction(['editions','heads'],'readwrite')
          const rows=tx.objectStore('editions'), index=tx.objectStore('heads')
          const req=rows.openCursor()
          req.onsuccess=()=>{
            const {head,content}=req.result.value
            index.clear();rows.clear()
            for(let i=0;i<size;i++){
              const id=crypto.randomUUID(),title='稿件 '+i,h={...head,id,workId:id,title}
              index.put(h,id)
              rows.put({head:h,content:{...content,title,article_id:id,body:'Synthetic '.repeat(50)+(i===size-1?'FINDABLE':'')}},id)
            }
          }
          tx.oncomplete=resolve;tx.onabort=()=>reject(tx.error)
        })
        db.close()
        }""",size)
        startup=measure(p,lambda:(p.reload(),p.wait_for_selector('[data-ready=true]')))
        assert 0<p.locator('.entry').count()<=32
        p.get_by_role('button',name='搜索',exact=True).click()
        search=measure(p,lambda:(p.get_by_label('搜索作品').fill("findable"),p.get_by_text('稿件 '+str(size-1),exact=True).wait_for(),p.get_by_text('正在检索正文…').wait_for(state="hidden")))
        opening=measure(p,lambda:(p.locator('.entry').click(),p.get_by_label('正文 Markdown').wait_for()))
        p.get_by_text("返回日程",exact=False).click()
        month=measure(p,lambda:p.get_by_label("下一月").click())
        data[size]=dict(startup=startup,search=search,opening=opening,month=month)
        print(size,data[size],flush=True)
    Path(sys.argv[2]).write_text(json.dumps(data,indent=2))
    browser.close()
