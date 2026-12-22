import { describe, expect, it } from 'vitest'
import { sqlTokens } from './sqlTokens'

const kinds = (sql: string) => sqlTokens(sql).filter((t) => t.kind !== 'text').map((t) => `${t.kind}:${t.text}`)

describe('sqlTokens', () => {
  it('marks keywords, strings, numbers and comments', () => {
    expect(kinds("ALTER TABLE `order` MODIFY n varchar(32) -- note\n")).toEqual(['keyword:ALTER', 'keyword:TABLE', 'keyword:MODIFY', 'number:32', 'comment:-- note'])
    expect(kinds("update t set a = 'it''s 5' where id=7")).toEqual(['keyword:update', 'keyword:set', "string:'it''s 5'", 'keyword:where', 'number:7'])
  })
  it('never changes the text, including unfinished input', () => {
    for (const sql of ["SELECT 'open", '/* half', 'a"b`c', "x = 'back\\'slash'", '']) expect(sqlTokens(sql).map((t) => t.text).join('')).toBe(sql)
  })
})
