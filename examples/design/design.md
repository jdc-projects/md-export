---
title: Booking seats on the ferry
author: The software team
date: 2026-02-02
---

# Booking seats on the ferry

| Status | Owner             | Question                           |
| ------ | ----------------- | ---------------------------------- |
| Agreed | The software team | How do we never sell a seat twice? |

## Why

Passengers buy tickets on the pier, and find out there that a boat is full. They should be able to book a seat from home, and to trust
that it is theirs.

> [!IMPORTANT]
> Two people must never get the same seat, even if they pay at the same moment.

## How it works

A seat is held for ten minutes while its passenger pays. If they do not, others can have it again.

```mermaid
sequenceDiagram
  actor P as Passenger
  participant W as Website
  participant B as Bookings
  participant C as Card company
  P->>W: Choose a boat
  W->>B: Hold a seat
  B-->>W: Held for 10 minutes
  P->>W: Pay
  W->>C: Take the money
  C-->>W: Paid
  W->>B: Confirm
  B-->>P: Ticket by email
```

A seat is always in one of these states:

```mermaid
stateDiagram-v2
  direction LR
  [*] --> Free
  Free --> Held: hold
  Held --> Free: 10 minutes pass
  Held --> Sold: paid
  Sold --> Free: refund
```

## Holding a seat

The database decides who gets a seat, not our code. Of two requests at once, one changes a row and the other finds none to change:

```sql
UPDATE seats
SET state = 'held', held_by = $1, held_until = now() + interval '10 minutes'
WHERE id = $2
  AND (state = 'free' OR (state = 'held' AND held_until < now()))
RETURNING id;
```

```ts
export async function hold(seat: string, passenger: string): Promise<Hold> {
  const [row] = await database.query(HOLD_SEAT, [passenger, seat]);
  if (!row) throw new SeatTaken(seat); // the website offers the next one
  return { seat: row.id, minutes: 10 };
}
```

> [!TIP]
> No job has to free the seats that nobody paid for. The next request for one sees that its time is over.

## What else we thought of

| Idea                         | Why not                                             |
| ---------------------------- | --------------------------------------------------- |
| A lock in the website        | It runs on three servers, which do not share it     |
| A queue for all bookings     | Everybody waits, though few want the same seat      |
| Sell more seats than we have | A passenger left on the pier is what we want to end |

## What is left to do

- [x] Agree how long a seat is held
- [x] Try 500 bookings at once
- [ ] Refunds
- [ ] Tell the crew who has booked

> [!WARNING]
> The website must not take a payment once the ten minutes are over. The card company allows us to cancel one within a minute.
