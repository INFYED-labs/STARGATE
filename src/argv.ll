; Native integer profile. Consume exactly one signed decimal argument.
; Build negative magnitudes directly so INT64_MIN is representable.
@grant = internal global i64 0
define internal void @read_grant(i32 %argc, ptr %argv) {
entry:
  %one = icmp eq i32 %argc, 2
  br i1 %one, label %first, label %bad
first:
  %slot = getelementptr ptr, ptr %argv, i64 1
  %start = load ptr, ptr %slot
  %ch = load i8, ptr %start
  %negative = icmp eq i8 %ch, 45
  %plus = icmp eq i8 %ch, 43
  %signed = or i1 %negative, %plus
  %offset = zext i1 %signed to i64
  %digits = getelementptr i8, ptr %start, i64 %offset
  br label %digit
digit:
  %p = phi ptr [ %digits, %first ], [ %next, %advance ]
  %acc = phi i64 [ 0, %first ], [ %value, %advance ]
  %c = load i8, ptr %p
  %d = sub i8 %c, 48
  %valid = icmp ult i8 %d, 10
  br i1 %valid, label %accumulate, label %bad
accumulate:
  %pos = zext i8 %d to i64
  %neg = sub i64 0, %pos
  %delta = select i1 %negative, i64 %neg, i64 %pos
  %m = call {i64,i1} @llvm.smul.with.overflow.i64(i64 %acc, i64 10)
  %product = extractvalue {i64,i1} %m, 0
  %ov1 = extractvalue {i64,i1} %m, 1
  %a = call {i64,i1} @llvm.sadd.with.overflow.i64(i64 %product, i64 %delta)
  %value = extractvalue {i64,i1} %a, 0
  %ov2 = extractvalue {i64,i1} %a, 1
  %overflow = or i1 %ov1, %ov2
  br i1 %overflow, label %bad, label %advance
advance:
  %next = getelementptr i8, ptr %p, i64 1
  %peek = load i8, ptr %next
  %done = icmp eq i8 %peek, 0
  br i1 %done, label %finish, label %digit
finish:
  store i64 %value, ptr @grant
  ret void
bad:
  call void @exit(i32 27)
  unreachable
}
