call
arg=list-sessions
arg=-F
arg=#S	#{session_path}
call
arg=list-sessions
arg=-F
arg=#S
call
arg=has-session
arg=-t
arg=200| managed | feature/s
call
arg=new-session
arg=-d
arg=-s
arg=200| managed | feature/s
arg=-c
arg=<ROOT>/fx/managed/feature/s
call
arg=attach-session
arg=-t
arg=200| managed | feature/s
