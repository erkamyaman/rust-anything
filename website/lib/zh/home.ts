import type { SHIPPING_TEXT } from '../../components/landing/ShippingReplay'

export const shipping: typeof SHIPPING_TEXT = {
  kind: '互动示例 · TypeScript → Rust',
  title: '这个移植版，你敢上线吗？',
  text: '订单满 $50 免运费。第一版 Rust 代码通过了 $49 和 $51 的测试。试试中间那笔订单。',
  run: '用免费 CLI 运行这个示例',
  pro: '查看 Pro 的评审',
  subtotal: '订单金额',
  fee: '运费 {fee}',
  mismatch: '不一致 · 多收 $5',
  allMatch: '一致 · 三笔订单全部相符',
  tryIt: '一致 · 上线之前，先试试 $50',
  restore: '重现 $50 处的错误',
  fix: '修正 Rust 规则，再试 $50',
  note: '在浏览器中用示例订单模拟，不会上传任何代码。',
}
