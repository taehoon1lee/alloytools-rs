# Last iteration was REJECTED and reverted by the driver
Iteration 6 (20261201-180852). Its commits are kept on branch `rejected/iter-006-20261201-180852` (inspect with `git log rejected/iter-006-20261201-180852` / `git diff 3cd9709cd7fc1aacda484350209714a2a48ef9d3 rejected/iter-006-20261201-180852`).
Reason: regression vs harness/results/best.json

Gate output (head):
```
Traceback (most recent call last):
  File "D:\sw\alloytoolRS\harness\check.py", line 381, in <module>
    sys.exit(main())
             ~~~~^^
  File "D:\sw\alloytoolRS\harness\check.py", line 282, in main
    out = list(ex.map(job, sorted(corpus, key=lambda e: e["lines"])))
  File "C:\Python313\Lib\concurrent\futures\_base.py", line 619, in result_iterator
    yield _result_or_cancel(fs.pop())
          ~~~~~~~~~~~~~~~~~^^^^^^^^^^
  File "C:\Python313\Lib\concurrent\futures\_base.py", line 317, in _result_or_cancel
    return fut.result(timeout)
           ~~~~~~~~~~^^^^^^^^^
  File "C:\Python313\Lib\concurrent\futures\_base.py", line 456, in result
    return self.__get_result()
           ~~~~~~~~~~~~~~~~~^^
  File "C:\Python313\Lib\concurrent\futures\_base.py", line 401, in __get_result
    raise self._exception
  File "C:\Python313\Lib\concurrent\futures\thread.py", line 59, in run
    result = self.fn(*self.args, **self.kwargs)
  File "D:\sw\alloytoolRS\harness\check.py", line 278, in job
    r = run_rust_entry(e, g, a.count)
  File "D:\sw\alloytoolRS\harness\check.py", line 98, in run_rust_entry
    rc, out, err, el = run_proc(rust_cmd(path, cid, extra), timeout_s=tmo / 1000 + 15)
                       ~~~~~~~~^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
  File "D:\sw\alloytoolRS\harness\common.py", line 49, in run_proc
    p = subprocess.Popen(cmd, cwd=str(cwd), stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                         stdin=subprocess.DEVNULL)
  File "C:\Python313\Lib\subprocess.py", line 1039, in __init__
    self._execute_child(args, executable, preexec_fn, close_fds,
    ~~~~~~~~~~~~~~~~~~~^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
                        pass_fds, cwd, env,
                        ^^^^^^^^^^^^^^^^^^^
    ...<5 lines>...
                        gid, gids, uid, umask,
                        ^^^^^^^^^^^^^^^^^^^^^^
                        start_new_session, process_group)
                        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
  File "C:\Python313\Lib\subprocess.py", line 1554, in _execute_child
    hp, ht, pid, tid = _winapi.CreateProcess(executable, args,
                       ~~~~~~~~~~~~~~~~~~~~~^^^^^^^^^^^^^^^^^^
                             # no special security
                             ^^^^^^^^^^^^^^^^^^^^^
    ...<4 lines>...
                             cwd,
                             ^^^^
                             startupinfo)
                             ^^^^^^^^^^^^
PermissionError: [WinError 5] ?≪꽭?ㅺ? 嫄곕??섏뿀?듬땲??
```

Read this, learn from it (see loop/NOTES.md), then `git rm loop/LAST_REJECTED.md` in your iteration's commit.
