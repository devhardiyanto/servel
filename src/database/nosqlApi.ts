import { invoke } from '@tauri-apps/api/core'

export interface RedisKey { token: string; name: string; kind: string }
export interface RedisScan { cursor: string; keys: RedisKey[] }
export interface RedisKeyValue { kind: string; ttl: number | null; length: number; partial: boolean; bytes: number | null; data: unknown }
export interface RedisNewKey { name: string; kind: string; field: string; value: string }

export const dbRedisScan = (id: string, cursor: string, pattern: string) =>
  invoke<RedisScan>('db_redis_scan', { id, cursor, pattern })
export const dbRedisValue = (id: string, token: string) =>
  invoke<RedisKeyValue>('db_redis_value', { id, token })
export const dbRedisExpiry = (id: string, token: string, seconds: number | null) =>
  invoke<void>('db_redis_expiry', { id, token, seconds })
export const dbRedisDelete = (id: string, tokens: string[]) =>
  invoke<number>('db_redis_delete', { id, tokens })
export const dbRedisAdd = (id: string, key: RedisNewKey) => invoke<string>('db_redis_add', { id, key })
export const dbRedisField = (id: string, token: string, field: string, value: string) =>
  invoke<void>('db_redis_field', { id, token, field, value })
export const dbRedisRename = (id: string, token: string, name: string) => invoke<string>('db_redis_rename', { id, token, name })
export const dbRedisFlush = (id: string, database: number) => invoke<void>('db_redis_flush', { id, database })
export const dbRedisConsole = (id: string, input: string) =>
  invoke<unknown>('db_redis_console', { id, input })

export interface MongoCollection { database: string; name: string }
export interface MongoFind { filter: string; sort: string; projection: string; offset: number; limit: number }
export interface MongoPage { documents: string[]; hasMore: boolean; total: number | null; ms: number }
export interface MongoDiagnostic { message: string; line: number; column: number }
export interface MongoValidation { validator: string; level: string; action: string }
export interface MongoIndexInput { keys: string; name: string; unique: boolean }

export const dbMongoFormat = (input: string) => invoke<string>('db_mongo_format', { input })
export const dbMongoValidate = (input: string) => invoke<MongoDiagnostic | null>('db_mongo_validate', { input })
export const dbMongoFind = (id: string, target: MongoCollection, request: MongoFind) =>
  invoke<MongoPage>('db_mongo_find', { id, target, request })
export const dbMongoGet = (id: string, target: MongoCollection, key: string) =>
  invoke<string>('db_mongo_get', { id, target, key })
export const dbMongoSave = (id: string, target: MongoCollection, original: string | null, input: string) =>
  invoke<void>('db_mongo_save', { id, target, original, input })
export const dbMongoDelete = (id: string, target: MongoCollection, key: string) =>
  invoke<void>('db_mongo_delete', { id, target, key })
export const dbMongoIndexes = (id: string, target: MongoCollection) =>
  invoke<string[]>('db_mongo_indexes', { id, target })
export const dbMongoCreateIndex = (id: string, target: MongoCollection, request: MongoIndexInput) =>
  invoke<void>('db_mongo_create_index', { id, target, request })
export const dbMongoDropIndex = (id: string, target: MongoCollection, name: string) =>
  invoke<void>('db_mongo_drop_index', { id, target, name })
export const dbMongoValidation = (id: string, target: MongoCollection) =>
  invoke<MongoValidation>('db_mongo_validation', { id, target })
