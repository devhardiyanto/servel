// Memecah SQL menjadi potongan berwarna untuk SqlCode. Hanya tampilan:
// potongan yang digabung selalu sama dengan teks asalnya.
export type SqlTokenKind = 'keyword' | 'string' | 'number' | 'comment' | 'text'
export interface SqlToken { kind: SqlTokenKind; text: string }

const KEYWORDS = new Set(`ADD AFTER ALTER AND AS ASC AUTO_INCREMENT BEGIN BETWEEN BY CASCADE CHECK COLUMN COMMENT COMMIT CONSTRAINT CREATE
DEFAULT DELETE DESC DISTINCT DROP EXISTS FOREIGN FROM GROUP HAVING IF IN INDEX INSERT INTO IS JOIN KEY LEFT LIKE LIMIT MODIFY NOT NULL
OFFSET ON OR ORDER PRIMARY REFERENCES RENAME RESTRICT RETURNING SELECT SET TABLE TO TRUNCATE TYPE UNIQUE UNSIGNED UPDATE USING VALUES VIEW WHERE WITH`.split(/\s+/))

const RX = /(--[^\n]*|\/\*[\s\S]*?\*\/)|('(?:''|\\.|[^'\\])*')|(`[^`]*`|"[^"]*")|([A-Za-z_][\w$]*)|(\d+(?:\.\d+)?)|([\s\S])/g

export function sqlTokens(sql: string): SqlToken[] {
  const out: SqlToken[] = []
  for (const m of sql.matchAll(RX)) {
    const kind: SqlTokenKind = m[1] ? 'comment' : m[2] ? 'string' : m[4] && KEYWORDS.has(m[4].toUpperCase()) ? 'keyword' : m[5] ? 'number' : 'text'
    const last = out[out.length - 1]
    if (last?.kind === kind) last.text += m[0]
    else out.push({ kind, text: m[0] })
  }
  return out
}
