package com.dbeaver.gemini.chat.schema;

import org.jkiss.dbeaver.model.DBPDataSource;
import org.jkiss.dbeaver.model.DBPDataSourceContainer;
import org.jkiss.dbeaver.model.exec.DBCExecutionContext;
import org.jkiss.dbeaver.model.exec.DBCExecutionContextDefaults;
import org.jkiss.dbeaver.model.runtime.DBRProgressMonitor;
import org.jkiss.dbeaver.model.runtime.VoidProgressMonitor;
import org.jkiss.dbeaver.model.sql.SQLDialect;
import org.jkiss.dbeaver.model.struct.DBSEntity;
import org.jkiss.dbeaver.model.struct.DBSEntityAssociation;
import org.jkiss.dbeaver.model.struct.DBSEntityAttribute;
import org.jkiss.dbeaver.model.struct.DBSEntityAttributeRef;
import org.jkiss.dbeaver.model.struct.DBSEntityConstraint;
import org.jkiss.dbeaver.model.struct.DBSEntityConstraintType;
import org.jkiss.dbeaver.model.struct.DBSEntityReferrer;
import org.jkiss.dbeaver.model.struct.DBSEntityType;
import org.jkiss.dbeaver.model.struct.DBSObject;
import org.jkiss.dbeaver.model.struct.DBSObjectContainer;
import org.jkiss.dbeaver.model.struct.cache.DBSObjectCache;
import org.jkiss.dbeaver.ui.editors.sql.SQLEditor;

import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;

public final class SchemaExtractor {
    private static final int DEFAULT_MAX_TABLES = 60;
    private static final Set<String> SYSTEM_CONTAINERS = Set.of(
            "information_schema", "performance_schema", "mysql", "sys",
            "pg_catalog", "pg_toast", "pg_temp_1", "sysibm", "syscat", "sysstat"
    );

    private SchemaExtractor() {
    }

    public static SchemaInfo listContext(SQLEditor editor) {
        return extractInternal(editor, null, false);
    }

    public static SchemaInfo extract(SQLEditor editor, List<String> selectedTables) {
        return extractInternal(editor, selectedTables, true);
    }

    private static SchemaInfo extractInternal(SQLEditor editor, List<String> selectedTables, boolean describeColumns) {
        if (editor == null) {
            return new SchemaInfo("default", "Chưa mở SQL Editor", "SQL", false,
                    Collections.emptyList(), 0, "", "");
        }

        DBPDataSourceContainer container = editor.getDataSourceContainer();
        String connId = container != null ? container.getId() : "default";
        String connName = container != null ? container.getName() : "Chưa kết nối";
        String dialectName = resolveDialectName(editor, container);

        DBPDataSource dataSource = editor.getDataSource();
        if (dataSource == null) {
            return new SchemaInfo(connId, connName, dialectName, false,
                    Collections.emptyList(), 0, "", "");
        }

        DBRProgressMonitor monitor = new VoidProgressMonitor();
        Map<String, DBSEntity> discovered = new LinkedHashMap<>();

        try {
            DBCExecutionContext execCtx = editor.getExecutionContext();
            DBSObjectContainer defaultContainer = resolveDefaultContainer(execCtx);
            if (defaultContainer != null) {
                collectEntities(monitor, defaultContainer, "", discovered, 0);
            }
            // Fallback for MySQL/PostgreSQL when no default database/schema is active
            if (discovered.isEmpty() && dataSource instanceof DBSObjectContainer root) {
                collectEntitiesAcrossDatabases(monitor, root, discovered);
            }
        } catch (Exception ignored) {
        }

        List<String> allNames = new ArrayList<>(discovered.keySet());
        if (!describeColumns) {
            return new SchemaInfo(connId, connName, dialectName, true,
                    allNames, Math.min(allNames.size(), DEFAULT_MAX_TABLES), "", "");
        }

        Set<String> filter = new HashSet<>();
        if (selectedTables != null) {
            for (String t : selectedTables) {
                if (t != null && !t.isBlank()) {
                    filter.add(t);
                }
            }
        }

        List<Map.Entry<String, DBSEntity>> toDescribe = new ArrayList<>();
        if (!filter.isEmpty()) {
            for (Map.Entry<String, DBSEntity> entry : discovered.entrySet()) {
                if (filter.contains(entry.getKey())) {
                    toDescribe.add(entry);
                }
            }
        } else {
            for (Map.Entry<String, DBSEntity> entry : discovered.entrySet()) {
                if (toDescribe.size() >= DEFAULT_MAX_TABLES) {
                    break;
                }
                toDescribe.add(entry);
            }
        }

        StringBuilder sb = new StringBuilder();
        for (Map.Entry<String, DBSEntity> entry : toDescribe) {
            String line = describeEntity(monitor, entry.getKey(), entry.getValue());
            if (!line.isEmpty()) {
                sb.append(line).append("\n");
            }
        }
        if (filter.isEmpty() && allNames.size() > toDescribe.size()) {
            sb.append("-- (Showing ").append(toDescribe.size()).append(" of ")
                    .append(allNames.size()).append(" tables)\n");
        }

        String schemaText = sb.toString().trim();
        String digest = sha256(dialectName + "\n" + schemaText);
        return new SchemaInfo(connId, connName, dialectName, true,
                allNames, toDescribe.size(), schemaText, digest);
    }

    private static String resolveDialectName(SQLEditor editor, DBPDataSourceContainer container) {
        try {
            SQLDialect dialect = editor.getSQLDialect();
            if (dialect != null && dialect.getDialectName() != null && !dialect.getDialectName().isBlank()) {
                return dialect.getDialectName();
            }
        } catch (Exception ignored) {
        }
        if (container != null && container.getDriver() != null && container.getDriver().getName() != null) {
            return container.getDriver().getName();
        }
        return "MySQL";
    }

    private static DBSObjectContainer resolveDefaultContainer(DBCExecutionContext execCtx) {
        if (execCtx == null) {
            return null;
        }
        try {
            DBCExecutionContextDefaults<?, ?> defaults = execCtx.getContextDefaults();
            if (defaults != null) {
                DBSObject defSchema = defaults.getDefaultSchema();
                if (defSchema instanceof DBSObjectContainer sc) {
                    return sc;
                }
                DBSObject defCatalog = defaults.getDefaultCatalog();
                if (defCatalog instanceof DBSObjectContainer cc) {
                    return cc;
                }
            }
        } catch (Exception ignored) {
        }
        return null;
    }

    private static void collectEntitiesAcrossDatabases(
            DBRProgressMonitor monitor,
            DBSObjectContainer root,
            Map<String, DBSEntity> out) {
        List<DBSObject> children = readCachedChildren(root);
        if (children.isEmpty()) {
            return;
        }
        List<DBSObjectContainer> userDbs = new ArrayList<>();
        for (DBSObject child : children) {
            if (child == null) {
                continue;
            }
            if (child instanceof DBSEntity entity) {
                DBSEntityType type = entity.getEntityType();
                if (type == DBSEntityType.TABLE || type == DBSEntityType.VIEW) {
                    String name = entity.getName();
                    if (name != null && !name.isBlank()) {
                        out.putIfAbsent(name, entity);
                    }
                }
            } else if (child instanceof DBSObjectContainer sub) {
                String lower = child.getName() == null ? "" : child.getName().toLowerCase(Locale.ROOT);
                if (!SYSTEM_CONTAINERS.contains(lower)) {
                    userDbs.add(sub);
                }
            }
        }
        if (!out.isEmpty()) {
            return;
        }
        boolean qualify = userDbs.size() > 1;
        for (DBSObjectContainer db : userDbs) {
            String prefix = qualify && db.getName() != null ? db.getName() + "." : "";
            collectEntities(monitor, db, prefix, out, 1);
            if (out.size() >= 500) {
                break;
            }
        }
    }

    private static void collectEntities(
            DBRProgressMonitor monitor,
            DBSObjectContainer container,
            String prefix,
            Map<String, DBSEntity> out,
            int depth) {
        if (depth > 2 || out.size() >= 500) {
            return;
        }
        List<DBSObject> children = readCachedChildren(container);
        if (children.isEmpty()) {
            return;
        }

        List<DBSObjectContainer> subContainers = new ArrayList<>();
        for (DBSObject child : children) {
            if (child == null) {
                continue;
            }
            if (child instanceof DBSEntity entity) {
                DBSEntityType type = entity.getEntityType();
                if (type == DBSEntityType.TABLE || type == DBSEntityType.VIEW) {
                    String name = entity.getName();
                    if (name != null && !name.isBlank()) {
                        out.putIfAbsent(prefix + name, entity);
                    }
                }
            } else if (child instanceof DBSObjectContainer sub) {
                String lower = child.getName() == null ? "" : child.getName().toLowerCase(Locale.ROOT);
                if (!SYSTEM_CONTAINERS.contains(lower)) {
                    subContainers.add(sub);
                }
            }
        }

        if (out.isEmpty() && depth < 2) {
            for (DBSObjectContainer sub : subContainers) {
                String nextPrefix = sub.getName() != null && subContainers.size() > 1
                        ? prefix + sub.getName() + "."
                        : prefix;
                collectEntities(monitor, sub, nextPrefix, out, depth + 1);
                if (out.size() >= 500) {
                    break;
                }
            }
        }
    }

    private static String describeEntity(DBRProgressMonitor monitor, String tableName, DBSEntity entity) {
        try {
            List<DBSEntityAttribute> attrs = readCachedAttributes(entity);
            if (attrs.isEmpty()) {
                return tableName + "()";
            }

            Set<String> pkCols = new HashSet<>();
            try {
                List<DBSEntityConstraint> constraints = readCachedConstraints(entity);
                for (DBSEntityConstraint c : constraints) {
                    if (c.getConstraintType() == DBSEntityConstraintType.PRIMARY_KEY
                            && c instanceof DBSEntityReferrer ref) {
                        List<? extends DBSEntityAttributeRef> refs = ref.getAttributeReferences(monitor);
                        if (refs != null) {
                            for (DBSEntityAttributeRef ar : refs) {
                                if (ar.getAttribute() != null) {
                                    pkCols.add(ar.getAttribute().getName());
                                }
                            }
                        }
                    }
                }
            } catch (Exception ignored) {
            }

            Map<String, String> fkRefs = new HashMap<>();
            try {
                List<DBSEntityAssociation> assocs = readCachedAssociations(entity);
                for (DBSEntityAssociation assoc : assocs) {
                    DBSEntity target = assoc.getAssociatedEntity();
                    if (target == null || !(assoc instanceof DBSEntityReferrer srcRef)) {
                        continue;
                    }
                    List<? extends DBSEntityAttributeRef> srcCols = srcRef.getAttributeReferences(monitor);
                    List<? extends DBSEntityAttributeRef> tgtCols = null;
                    if (assoc.getReferencedConstraint() instanceof DBSEntityReferrer tgtRef) {
                        tgtCols = tgtRef.getAttributeReferences(monitor);
                    }
                    if (srcCols != null) {
                        for (int i = 0; i < srcCols.size(); i++) {
                            DBSEntityAttribute srcAttr = srcCols.get(i).getAttribute();
                            if (srcAttr == null) {
                                continue;
                            }
                            String targetSpec = target.getName();
                            if (tgtCols != null && i < tgtCols.size() && tgtCols.get(i).getAttribute() != null) {
                                targetSpec = targetSpec + "." + tgtCols.get(i).getAttribute().getName();
                            }
                            fkRefs.put(srcAttr.getName(), targetSpec);
                        }
                    }
                }
            } catch (Exception ignored) {
            }

            StringBuilder sb = new StringBuilder();
            sb.append(tableName).append("(");
            for (int i = 0; i < attrs.size(); i++) {
                DBSEntityAttribute a = attrs.get(i);
                if (i > 0) {
                    sb.append(", ");
                }
                String colName = a.getName();
                sb.append(colName);
                String typeName = a.getTypeName();
                if (typeName != null && !typeName.isBlank()) {
                    sb.append(" ").append(typeName);
                }
                if (pkCols.contains(colName)) {
                    sb.append(" PK");
                } else if (a.isRequired()) {
                    sb.append(" NN");
                }
                String fk = fkRefs.get(colName);
                if (fk != null) {
                    sb.append(" -> ").append(fk);
                }
            }
            sb.append(")");
            return sb.toString();
        } catch (Exception e) {
            return tableName + "()";
        }
    }

    /**
     * Zero-DB-Touch: reads ONLY already-cached child objects from DBeaver's in-memory DBSObjectCache.
     * Never calls getChildren(monitor) or getAllObjects(monitor, ...), so 0 SQL queries are sent.
     */
    private static List<DBSObject> readCachedChildren(DBSObject container) {
        if (container == null) {
            return Collections.emptyList();
        }
        String[] cacheGetters = {
                "getTableCache", "getCatalogCache", "getSchemaCache",
                "getDatabaseCache", "getObjectsCache", "getChildCache",
                "getObjectCache", "getCache"
        };
        List<DBSObject> out = new ArrayList<>();
        Set<DBSObject> seen = new HashSet<>();
        for (String name : cacheGetters) {
            Object cacheObj = invokeNoArg(container, name);
            if (cacheObj instanceof DBSObjectCache<?, ?> cache) {
                try {
                    List<?> cached = cache.getCachedObjects();
                    if (cached != null) {
                        for (Object item : cached) {
                            if (item instanceof DBSObject obj && seen.add(obj)) {
                                out.add(obj);
                            }
                        }
                    }
                } catch (Exception ignored) {
                }
            }
        }
        return out;
    }

    /**
     * Zero-DB-Touch: reads ONLY already-cached columns from DBeaver's RAM cache.
     */
    private static List<DBSEntityAttribute> readCachedAttributes(DBSEntity entity) {
        if (entity == null) {
            return Collections.emptyList();
        }
        List<DBSEntityAttribute> out = new ArrayList<>();
        Object direct = invokeNoArg(entity, "getCachedAttributes");
        if (direct instanceof Collection<?> col) {
            for (Object item : col) {
                if (item instanceof DBSEntityAttribute attr) {
                    out.add(attr);
                }
            }
            if (!out.isEmpty()) {
                return out;
            }
        }
        Object structCache = invokeNoArg(entity, "getCache");
        for (Object item : readChildrenCacheObjects(structCache, entity)) {
            if (item instanceof DBSEntityAttribute attr) {
                out.add(attr);
            }
        }
        return out;
    }

    /**
     * Zero-DB-Touch: reads ONLY already-cached constraints (e.g. PKs) from DBeaver's RAM cache.
     */
    private static List<DBSEntityConstraint> readCachedConstraints(DBSEntity entity) {
        if (entity == null) {
            return Collections.emptyList();
        }
        List<DBSEntityConstraint> out = new ArrayList<>();
        DBSObject parent = entity.getParentObject();
        if (parent != null) {
            for (String getter : new String[]{"getUniqueKeyCache", "getConstraintCache"}) {
                Object cache = invokeNoArg(parent, getter);
                for (Object item : readChildrenCacheObjects(cache, entity)) {
                    if (item instanceof DBSEntityConstraint c) {
                        out.add(c);
                    }
                }
            }
        }
        return out;
    }

    /**
     * Zero-DB-Touch: reads ONLY already-cached foreign key associations from DBeaver's RAM cache.
     */
    private static List<DBSEntityAssociation> readCachedAssociations(DBSEntity entity) {
        if (entity == null) {
            return Collections.emptyList();
        }
        List<DBSEntityAssociation> out = new ArrayList<>();
        Object fkCache = invokeNoArg(entity, "getForeignKeyCache");
        if (fkCache instanceof DBSObjectCache<?, ?> cache) {
            try {
                List<?> cached = cache.getCachedObjects();
                if (cached != null) {
                    for (Object item : cached) {
                        if (item instanceof DBSEntityAssociation a) {
                            out.add(a);
                        }
                    }
                }
            } catch (Exception ignored) {
            }
        }
        if (out.isEmpty() && entity.getParentObject() != null) {
            Object parentFkCache = invokeNoArg(entity.getParentObject(), "getForeignKeyCache");
            for (Object item : readChildrenCacheObjects(parentFkCache, entity)) {
                if (item instanceof DBSEntityAssociation a) {
                    out.add(a);
                }
            }
        }
        return out;
    }

    private static List<?> readChildrenCacheObjects(Object structCache, Object owner) {
        if (structCache == null || owner == null) {
            return Collections.emptyList();
        }
        try {
            for (Method m : structCache.getClass().getMethods()) {
                if ("getChildrenCache".equals(m.getName()) && m.getParameterCount() == 1) {
                    if (m.getParameterTypes()[0].isInstance(owner)) {
                        Object nested = m.invoke(structCache, owner);
                        if (nested instanceof DBSObjectCache<?, ?> oc) {
                            List<?> cached = oc.getCachedObjects();
                            return cached != null ? cached : Collections.emptyList();
                        }
                    }
                }
            }
        } catch (Exception ignored) {
        }
        return Collections.emptyList();
    }

    private static Object invokeNoArg(Object target, String methodName) {
        if (target == null) {
            return null;
        }
        try {
            Method m = target.getClass().getMethod(methodName);
            return m.invoke(target);
        } catch (Exception ignored) {
            return null;
        }
    }

    private static String sha256(String input) {
        try {
            MessageDigest md = MessageDigest.getInstance("SHA-256");
            byte[] bytes = md.digest(input.getBytes(StandardCharsets.UTF_8));
            StringBuilder sb = new StringBuilder();
            for (byte b : bytes) {
                sb.append(String.format("%02x", b));
            }
            return sb.toString();
        } catch (Exception e) {
            return Integer.toHexString(input.hashCode());
        }
    }
}
