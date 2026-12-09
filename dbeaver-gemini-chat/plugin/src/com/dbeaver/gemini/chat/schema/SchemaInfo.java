package com.dbeaver.gemini.chat.schema;

import java.util.Collections;
import java.util.List;

public class SchemaInfo {
    private final String connectionId;
    private final String connectionName;
    private final String dialectName;
    private final boolean connected;
    private final List<String> allTableNames;
    private final int includedTableCount;
    private final String schemaText;
    private final String schemaDigest;

    public SchemaInfo(
            String connectionId,
            String connectionName,
            String dialectName,
            boolean connected,
            List<String> allTableNames,
            int includedTableCount,
            String schemaText,
            String schemaDigest) {
        this.connectionId = connectionId;
        this.connectionName = connectionName;
        this.dialectName = dialectName;
        this.connected = connected;
        this.allTableNames = allTableNames == null ? Collections.emptyList() : Collections.unmodifiableList(allTableNames);
        this.includedTableCount = includedTableCount;
        this.schemaText = schemaText == null ? "" : schemaText;
        this.schemaDigest = schemaDigest == null ? "" : schemaDigest;
    }

    public String getConnectionId() {
        return connectionId;
    }

    public String getConnectionName() {
        return connectionName;
    }

    public String getDialectName() {
        return dialectName;
    }

    public boolean isConnected() {
        return connected;
    }

    public List<String> getAllTableNames() {
        return allTableNames;
    }

    public int getIncludedTableCount() {
        return includedTableCount;
    }

    public String getSchemaText() {
        return schemaText;
    }

    public String getSchemaDigest() {
        return schemaDigest;
    }
}
