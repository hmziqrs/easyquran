import type { Database, SqlValue as WasmSqlValue } from "@sqlite.org/sqlite-wasm";

import type { QuranQueryRunner, SqlRow, SqlValue } from "./sql.ts";

export function createWasmQueryRunner(database: Database): QuranQueryRunner {
  return {
    all(sql: string, params: readonly SqlValue[] = []): SqlRow[] {
      const bind = params as WasmSqlValue[];
      const resultRows: Record<string, SqlValue>[] = [];
      database.exec({
        sql,
        bind,
        rowMode: "object",
        resultRows,
      });
      return resultRows;
    },
  };
}
