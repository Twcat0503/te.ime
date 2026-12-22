# te-sync hub：Cloudflare Worker

和 `te-sync hub serve` 相同 API 的 hub，部署到你自己的 Cloudflare 帳號，有公開的 HTTPS 網址，不需要一台常開的電腦。它只保存各裝置加密後的快照，看不到內容（[ADR-0028](../../../docs/adr/0028-sync-plugin.md)）。不確定要不要用 Worker，先看[架設同步用的 hub](../../../docs/sync-hub.md)。

> 狀態：以 `node --test` 與記憶體裡的假 KV 測試過，還沒有實際部署過。

## 部署

需要 Node.js 與 Cloudflare 帳號，在這個資料夾裡：

```sh
npx wrangler login
npx wrangler kv namespace create HUB        # 把印出的 id 填進 wrangler.toml
npx wrangler secret put HUB_SECRET          # 輸入至少 16 個字的隨機字串，例如 te-sync hub secret 產生的
npx wrangler deploy
```

部署完成會印出網址（`https://te-sync-hub.<你的子網域>.workers.dev`）。在每台裝置上：

```sh
te-sync setup hub https://te-sync-hub.<你的子網域>.workers.dev
```

先輸入 `HUB_SECRET`，再輸入同步密碼。

## 測試

```sh
node --test plugins/sync/worker/index.test.mjs
```

## 限制

- 每個項目最多 16 MiB、最多 256 個項目（一台裝置一個，加上 `group.txt`）。
- KV 是最終一致的：一台裝置剛上傳的快照，其他地區的裝置可能要等一分鐘左右才讀得到，下一輪同步就會拿到。
- Workers 免費方案的 KV 每天最多讀 100,000 次、寫 1,000 次、list 1,000 次（UTC 0 點重算，2026-12-11 查 Cloudflare 的 [KV 價格](https://developers.cloudflare.com/kv/platform/pricing/)）。每一輪同步，每台裝置讀 `group.txt`、項目索引與其他裝置的快照；只有快照內容變了才上傳（寫一次），平常不呼叫 list。`te-sync watch` 每 5 分鐘一輪時，一台一直在打字的裝置一天最多寫 288 次，5 台裝置一天約讀 9,000 次。
