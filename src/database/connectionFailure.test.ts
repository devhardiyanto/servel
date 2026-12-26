import { expect, it } from 'vitest'
import { kovaServiceFor } from './connectionFailure'
import type { ServiceDef } from '@/types/service'

const mysql = { id: 'mysql', name: 'MySQL', ports: [{ host: '3306', container: '3306' }] } as unknown as ServiceDef

it('hanya koneksi lokal di port service Kova yang cocok', () => {
  expect(kovaServiceFor({ host: '127.0.0.1', port: 3306 }, [mysql])).toBe(mysql)
  expect(kovaServiceFor({ host: 'db.example.com', port: 3306 }, [mysql])).toBeNull()
  expect(kovaServiceFor({ host: 'localhost', port: 5432 }, [mysql])).toBeNull()
  expect(kovaServiceFor(null, [mysql])).toBeNull()
})
