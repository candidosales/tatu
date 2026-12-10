// Fake log rows shared by the three mockups.
const R = [
  ['INFO','i','<b class="font-semibold text-[#f4efe6]">GET /health</b> <span class="i">200</span> <span class="k">busy=</span>84µs'],
  ['INFO','i','<b class="font-semibold text-[#f4efe6]">POST /multi-search</b> <span class="i">200</span> <span class="k">host=</span>meilisearch.vps-wings.org <span class="k">user_agent=</span>node <span class="k">busy=</span>654µs <span class="k">idle=</span>19.3ms'],
  ['WARN','w','<b class="font-semibold text-[#f4efe6]">GET /indexes</b> <span class="w">403</span> <span class="k">query=</span>limit=100 <span class="k">error=</span><span class="w">The provided API key is invalid.</span>','wr'],
  ['ERROR','e','<span class="k">tracing_actix_web::middleware</span> Error encountered while processing the incoming HTTP request: ResponseError { code: 403, message: "The provided API key is invalid.", error_code: "invalid_api_key", error_type: "auth" }','er'],
  ['INFO','i','<b class="font-semibold text-[#f4efe6]">GET /api/posts</b> <span class="i">200</span> <span class="k">80ms</span> <span class="k">?</span>fields[0]=id&amp;fields[1]=title&amp;fields[2]=slug&amp;pagination[limit]=3&amp;sort[0]=publishedIn%3Adesc'],
]
document.querySelectorAll('[data-log]').forEach((box) => {
  let html = ''
  for (let n = 0; n < +box.dataset.log; n++) {
    const [lv, c, msg, row = ''] = R[n % R.length]
    const s = 10 + n
    html += `<div class="l ${row}"><span class="t">02:54:${String(s % 60).padStart(2, '0')}</span><span class="${c}">${lv}</span><span>${msg}</span></div>`
  }
  box.insertAdjacentHTML('beforeend', html)
  box.scrollTop = box.scrollHeight
})
