// Run after npm run build. Route the built UI locally and simulate native events.
import assert from "node:assert/strict";
import { chromium } from "playwright-core";
const browser = await chromium.launch({executablePath:process.env.CHROMIUM_PATH});
try {
  const page = await browser.newPage({viewport:{width:320,height:56},deviceScaleFactor:2});
  await page.route("**/*", route => {
    const path = new URL(route.request().url()).pathname;
    return route.fulfill({path: "dist" + (path === "/" ? "/index.html" : path)});
  });
  await page.addInitScript(() => {
    window.session = {revision:0,phase:"idle",note:"",level:0,voice:"",route:""};
    window.__TAURI__ = {core:{invoke: async (_, {op,data}) => {
      if(op==="state") return {...window.session};
      if(op==="layout") window.layout=data;
      if(op==="stop") Object.assign(window.session,{phase:"idle",note:"",voice:"",revision:window.session.revision+1});
      if(op==="web") throw new Error("unexpected execution");
      return {};
    }}};
  });
  await page.goto("http://localhost/");
  await page.addStyleTag({content:"html:root { background: #cfdef9; }"});
  async function check(mood) {
    await page.locator('.kiki[data-mood="'+mood+'"]').waitFor({timeout:3000});
    const layout = await page.evaluate(()=>window.layout);
    await page.setViewportSize({width:layout.width,height:layout.height});
    assert(await page.evaluate(()=>document.body.scrollWidth<=innerWidth && document.body.offsetHeight<=innerHeight));
    if(process.env.KIKI_PREVIEWS) await page.screenshot({path:process.env.KIKI_PREVIEWS+"/"+mood+".png"});
    console.log(mood);
  }
  async function update(phase,note="",voice="") {
    await page.evaluate(data=>Object.assign(window.session,data,{revision:window.session.revision+1,heard:true,level:0.72}),{phase,note,voice});
  }
  await check("ready");
  await page.evaluate(()=>window.dispatchEvent(new Event("blur")));
  await check("sleep");
  await page.evaluate(()=>window.dispatchEvent(new Event("focus")));
  await update("listen");
  await check("listen");
  await update("draft","已转成文字","搜索天气");
  await check("draft");
  assert.equal(await page.locator("input").inputValue(),"搜索天气");
  await page.locator("input").press("Enter");
  await check("ask");
  await page.keyboard.press("Escape");
  await page.locator("input").fill("打开音乐");
  await page.locator("input").press("Enter");
  await update("launch","正在打开音乐…");
  await check("work");
  await update("done","已打开音乐");
  await check("done");
  await update("error","无法打开音乐");
  await check("error");
  await page.getByLabel("恢复上次指令，确认后重试").click();
  await check("draft");
  assert.equal(await page.locator("input").inputValue(),"打开音乐");
} finally {
  await browser.close();
}
