import type { TableRef, TreeNode } from './api'

export const systemPath = '\u0001system'
const databases = new Set(['information_schema', 'mysql', 'performance_schema', 'sys'])
export const isSystemDatabase = (node: TreeNode) => node.kind === 'database' && databases.has(node.name)

export function groupMysqlDatabases(nodes: TreeNode[]): TreeNode[] {
  const count = nodes.filter(isSystemDatabase).length
  return count ? [...nodes.filter((node) => !isSystemDatabase(node)), {
    path: [systemPath], name: 'System', kind: 'group', detail: String(count), hasChildren: true,
  }] : nodes
}

export function selectTableSql(table: TableRef, mysql: boolean): string {
  const quote = mysql ? '`' : '"'
  const names = [mysql ? table.database : table.schema, table.name].filter((part): part is string => !!part)
  return `SELECT * FROM ${names.map((part) => quote + part.split(quote).join(quote + quote) + quote).join('.')};`
}
