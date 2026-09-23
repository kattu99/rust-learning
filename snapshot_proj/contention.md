
# Contention

- Multiple processes compete for the same resource simultaneously 
- This race condition is fundamentally an isolation problem, not an atomicity problem. Each transaction individually succeeds (atomicity is fine), but they interfere with each other because they can see the same data concurrently.

## Atomicity - group of operations fail or succeed together
- transactions don't prevent double-booking, insert would still run, they don't prevent other transactions from reading the same data concurrently

## Pessimistic Locking 
- expect they will happen and have explicit row locks
- lock serializes access, the predicate enforces correctness
- lock is a mechanism that prevents other database connections from accessing same data until lock is released.
- locks make sure that only one connection can modify a specific row at a time
- lock entire tables and you kill concurrency, if you hold them for seconds you create bottlenecks
- performance considerations are important when using locks - lock as few rows 

## Isolation levels control how much concurrent transactions can see of each other's changes.
- READ UNCOMMITTED - see uncommitted changes from other transactions
- READ COMMITTED - only see committed changes
- REPEATABLE READ - same read multiple times in a transaction
- SERIALIZABLE - literally run one after another
With SERIALIZABLE, the database automatically detects conflicts and aborts one transaction if they would interfere with each other. The aborted transaction must retry
It requires the database to track all reads and writes to detect potential conflicts, and transaction aborts waste work that must be redone

## Optimistic Concurrency Control
- Assume conflicts will happen and prevent them upfront, optimistic assumes conflicts are rare and detects them after they occur
- Significant performance benefit - let them proceed and retiry conflicts
Bob's UPDATE affects 0 rows (version mismatch).
-- The application MUST check the affected row count.
-- If 0 rows updated: ROLLBACK (don't insert the ticket!)
-- SQL won't raise an error on its own for a WHERE that matches nothing.