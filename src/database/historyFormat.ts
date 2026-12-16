// Waktu di history query (KD-Q2): hari ini `10:42`, kemarin `Yesterday 17:05`,
// selebihnya `Dec 14 17:05`.
const pad = (n: number) => String(n).padStart(2, '0')
const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec']

export function historyTime(time: number, now = Date.now()): string {
  const d = new Date(time)
  const clock = `${pad(d.getHours())}:${pad(d.getMinutes())}`
  const day = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime()
  const days = Math.round((day(new Date(now)) - day(d)) / 86_400_000)
  if (days === 0) return clock
  if (days === 1) return `Yesterday ${clock}`
  return `${MONTHS[d.getMonth()]} ${d.getDate()} ${clock}`
}
