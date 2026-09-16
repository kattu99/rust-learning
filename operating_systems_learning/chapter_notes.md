### Concurrency (Ch 26)
1. A critical section is a piece of code that accesses a shared resource, usually a variable or data structure.
2. A race condition (or data race [NM92]) arises if multiple threads of execution enter the critical section at roughly the same time; both attempt to update the shared data structure, leading to a surprising (and perhaps undesirable) outcome.
• An indeterminate program consists of one or more race conditions; the output of the program varies from run to run, depending on which threads ran when. The outcome is thus not deterministic, something we usually expect from computer systems.
• To avoid these problems, threads should use some kind of mutual exclusion primitives; doing so guarantees that only a single thread ever enters a critical section, thus avoiding races, and resulting in deterministic program outputs


## Thread APIs

- pthread_create() - create new thread and start execution, creator is parent and created is a child thread
- pthread_join() - wait for a specific thread to exit
- pthread_exit() - thread should exit itself 

### Synchronization
- How do you prevent race conditions when they share the same address space
- How do you express the logic to "wait on something" 
Thread execution is indeterministic with each executing its own stream of instructions yet every time one executes, its next instruction could be arbitrary instead. 
**Race Condition:** unprotected timing of execution, the result is indeterminate 
**Critical Section:** code that accesses a shared resource / data and may yield an incorrect result 

### Atomicity
- This is guaranteed by mutual exclusion among concurrent executions of critical sections via a lock
- acquire -- you grab a lock and mark it as acquired, if there are concurrent attempts only one must succeed, others must wait to compete again 
- release -- when leaving the critical section, release the lock and mark it as available 


1. Atomicity of access
2. Ordering of execution

> **ASIDE: THREAD API GUIDELINES**
>
> There are a number of small but important things to remember when you use the POSIX thread library (or really, any thread library) to build a multi-threaded program. They are:
>
> - **Keep it simple.** Above all else, any code to lock or signal between threads should be as simple as possible. Tricky thread interactions lead to bugs.
> - **Minimize thread interactions.** Try to keep the number of ways in which threads interact to a minimum. Each interaction should be carefully thought out and constructed with tried and true approaches (many of which we will learn about in the coming chapters).
> - **Initialize locks and condition variables.** Failure to do so will lead to code that sometimes works and sometimes fails in very strange ways.
> - **Check your return codes.** Of course, in any C and UNIX programming you do, you should be checking each and every return code, and it's true here as well. Failure to do so will lead to bizarre and hard to understand behavior, making you likely to (a) scream, (b) pull some of your hair out, or (c) both.
> - **Be careful with how you pass arguments to, and return values from, threads.** In particular, any time you are passing a reference to a variable allocated on the stack, you are probably doing something wrong.
> - **Each thread has its own stack.** As related to the point above, please remember that each thread has its own stack. Thus, if you have a locally-allocated variable inside of some function a thread is executing, it is essentially private to that thread; no other thread can (easily) access it. To share data between threads, the values must be in the heap or otherwise some locale that is globally accessible.
> - **Always use condition variables to signal between threads.** While it is often tempting to use a simple flag, don't do it.
> - **Use the manual pages.** On Linux, in particular, the pthread man pages are highly informative and discuss many of the nuances presented here, often in even more detail. Read them carefully.


## Implementing Locks
- *Correctness*: mutual exclusion must be enforced
- *Fairness*: each thread contending for a lock should get a fair chance at acquiring it, possibly considering their incoming order, and there should be no starvation. A lock waiter thread losing to 
the competition and never obtaining it
- *Performance*: the acquire and release themselves shouldn't incur too much and the lock should be against contention, multiple threads trying to acquire but none succeed in bounded time. 
- *Scalability*: with more CPU cores + lock competition, perf shouldn't drop badly

### Controlling Interrupts

```c
void acquire() {
    DisableInterrupts();
}

void release() {
    EnableInterrupts();
}
```
- controlling interrupts are privileged operations and we don't want threads to abuse this
- doesn't work on multi-proccessors as it shuts down the interrupt mechanism when anyone enters 
critical section
- can't do fine grained locking i.e. lock per key

### Hardware Instructions
- Pure load / store instructions with support from hardware asking it to support atomic instructions

* **Test-And-Set**: write a 1 to a memory location while returning old location simultaneously 
    ```
        TEST_AND_SET(addr) -> old_val
        // old_val = *addr;
        // *addr = 1;
        // return old_val;
    ```
* **Compare-and-Swap (CAS)**: compare the value on a memory location with a given value, and if they are the same, write a new value into it, again "simultaneously"
    ```
    COMPARE_AND_SWAP(addr, val, new_val) -> old_val
        // old_val = *addr;
        // if (old_val == val)
        //   *addr = new_val;
        // return old_val;

    ```
* **Load-Linked (LL)** & **Store-Conditional**(SC): A pair of instrucions used together, we use LL to load, and SC only is able to store if we don't have an LL going on
```
LOAD_LINKED(addr) -> val
// return *addr;
```

```
STORE_CONDITIONAL(addr, val) -> success?
// if (no LL to addr happening) {
//   *addr = val;
//   return 1;  // success
// } else
//   return 0;  // failed
```

* **Fetch-and-Add (FAA)**: increment a value while returning the old value at the location

```
FETCH_AND_ADD(addr) -> old_val
// old_val = *addr;
// *addr += 1;
// return old_val;
```

### Spinning vs. Blocking

A **spinning lock** (or *spinlock*, *non-blocking lock*) is a lock implementation where lock waiters spin in a loop checking for some condition. The examples given above are basic spinlocks. Spinlocks are typically used for low-level critical sections that are short, small, but invoked very frequently, e.g., in device drivers.

- *Advantage*: low latency for lock acquirement as there is no scheduling stuff kicking in — value changes reflect almost immediately
- *Disadvantages*:
    - Spinning occupies the whole CPU core and wastes CPU power if the waiting time is long, time that could have been used for scheduling another free thread in to do useful work
    - Spinning also introduces the cache invalidation traffic throttling problem if not handled properly
    - Spinning locks make sense only if the scheduler is preemptive, otherwise there is no way to break out of an infinite loop spin
    - Spinning also worsens certain cases of priority inversion, if we are using a priority-based scheduler

A **blocking lock** is a lock implementation where a lock waiter yields the core to the scheduler when the lock is currently taken. A lock waiter thread adds itself to the lock's wait queue and blocks the execution of itself (called *parking*, or *yielding*, or *descheduling*) to let some other free thread run on the core, until it gets woken up (typically by the previous lock holder) and scheduled back. It is designed for higher-level critical sections. The pros and cons are exactly the opposite of a spinlock.

- *Advantage*: not occupying full core during the waiting period, good for long critical sections
- *Disadvantage*: switching back and forth from/to the scheduler and doing scheduling stuff takes significant time, so if the critical sections are fast and invoked frequently, better just do spinning

For example, our previous TAS-based lock could be modified to do blocking and queueing instead:

```c
volatile queue_t *queue;
volatile int flag = 0;
volatile int guard = 0;  // essentially an internal "lock"
                         // protecting the flag variable

void acquire() {
    while (TEST_AND_SET(&guard, 1) == 1) {}
    if (flag == 0) {
        flag = 1;
        guard = 0;
    } else {
        queue_add(queue, self_tid);
        guard = 0;
        park();
    }
}

void release() {
    while (TEST_AND_SET(&guard, 1) == 1) {}
    if (queue_empty(queue))
        flag = 0;
    else
        unpark(queue_pop(queue));
    guard = 0;
}
```

The above code has one subtle problem called a **wakeup/waiting race**: what if a context switch happens right before the acquirer's `park()`, and the switched thread happens to release the lock? The releaser will try to unpark the not-yet-parked acquirer, so the acquirer could end up parking forever. One solution is to add a `setpark()` call before releasing `guard`, and let the `park()` call wake up immediately if any `unpark()` is made after `setpark()`.

```c
} else {
    queue_add(queue, self_tid);
    setpark();
    guard = 0;
    park();
}
```

There are also hybrid approaches mixing spinlocks with blocking locks, by first spinning for a while in case the lock is about to be released, otherwise go to park. It is referred to as a **two-phase lock**. For example, the Linux locks based on its `futex` syscall support is one such approach.